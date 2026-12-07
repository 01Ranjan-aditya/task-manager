use axum::{extract::State, Json};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    auth::{jwt, otp, password},
    error::{AppError, AppResult},
    extract::ApiJson,
    repo,
    routes::users::UserDto,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub login_challenge_id: Uuid,
    pub expires_at: DateTime<Utc>,
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct VerifyRequest {
    pub login_challenge_id: Uuid,
    pub code: String,
}

#[derive(Debug, Serialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    pub user: UserDto,
}

pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// `POST /auth/login` — step 1 of 2.
///
/// Checks email + password, then creates a login challenge and "emails" a 6-digit code.
/// Returns only a `login_challenge_id`; **no JWT is issued here**.
pub async fn login(
    State(state): State<AppState>,
    ApiJson(req): ApiJson<LoginRequest>,
) -> AppResult<Json<LoginResponse>> {
    let email = normalize_email(&req.email);
    if email.is_empty() || req.password.is_empty() {
        return Err(AppError::BadRequest(
            "email and password are required".into(),
        ));
    }

    // Same message for "no such user" and "wrong password" so the API doesn't reveal
    // which emails exist.
    let invalid = || AppError::Unauthorized("Invalid email or password".into());

    let user = repo::users::find_by_email(&state.db, &email)
        .await?
        .ok_or_else(invalid)?;
    if !password::verify(req.password, user.hashed_password.clone()).await? {
        return Err(invalid());
    }

    let challenge_id = Uuid::new_v4();
    let code = otp::generate_code();
    let code_hash = otp::hash_code(&state.config.otp_secret, challenge_id, &code);
    let expires_at = Utc::now() + Duration::seconds(state.config.otp_ttl_seconds);

    repo::challenges::insert(&state.db, challenge_id, user.id, &code_hash, expires_at).await?;
    state
        .mailer
        .send_login_code(&state.db, &user.email, &code, challenge_id, expires_at)
        .await?;

    Ok(Json(LoginResponse {
        login_challenge_id: challenge_id,
        expires_at,
        message: format!(
            "A verification code was sent to {}. It expires in {} minutes.",
            user.email,
            state.config.otp_ttl_seconds / 60
        ),
    }))
}

/// `POST /auth/verify-2fa` — step 2 of 2. Exchanges a valid, unexpired, unused code for a JWT.
pub async fn verify_2fa(
    State(state): State<AppState>,
    ApiJson(req): ApiJson<VerifyRequest>,
) -> AppResult<Json<TokenResponse>> {
    let code = req.code.trim();
    if !otp::is_well_formed(code) {
        return Err(AppError::BadRequest("code must be exactly 6 digits".into()));
    }

    let challenge = repo::challenges::find(&state.db, req.login_challenge_id)
        .await?
        .ok_or_else(|| AppError::Unauthorized("Unknown login challenge".into()))?;

    if challenge.consumed_at.is_some() {
        return Err(AppError::Unauthorized(
            "This verification code has already been used. Please log in again.".into(),
        ));
    }
    if challenge.expires_at <= Utc::now() {
        return Err(AppError::Unauthorized(
            "This verification code has expired. Please log in again.".into(),
        ));
    }
    let max_attempts = state.config.otp_max_attempts;
    if challenge.attempts >= max_attempts {
        return Err(AppError::TooManyRequests(
            "Too many incorrect codes for this login. Please log in again.".into(),
        ));
    }

    if !otp::verify_code(
        &state.config.otp_secret,
        challenge.id,
        code,
        &challenge.code_hash,
    ) {
        let attempts = repo::challenges::record_failed_attempt(&state.db, challenge.id).await?;
        let remaining = (max_attempts - attempts).max(0);
        return Err(AppError::Unauthorized(format!(
            "Incorrect verification code. {remaining} attempt(s) remaining."
        )));
    }

    // Atomic "use once": if two requests race with the same code, only one gets here.
    if !repo::challenges::consume(&state.db, challenge.id).await? {
        return Err(AppError::Unauthorized(
            "This verification code has already been used or has expired.".into(),
        ));
    }

    let user = repo::users::find_by_id(&state.db, challenge.user_id)
        .await?
        .ok_or_else(|| AppError::Unauthorized("User no longer exists".into()))?;
    let role = user.role()?;

    let access_token = jwt::issue(
        &state.config.jwt_secret,
        state.config.jwt_ttl_minutes,
        user.id,
        &user.email,
        role,
    )?;

    Ok(Json(TokenResponse {
        access_token,
        token_type: "Bearer",
        expires_in: state.config.jwt_ttl_minutes * 60,
        user: UserDto::try_from(&user)?,
    }))
}
