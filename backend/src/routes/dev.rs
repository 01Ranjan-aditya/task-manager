//! Development-only helpers. Not mounted unless APP_ENV=development.

use axum::{extract::State, Json};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    error::{AppError, AppResult},
    extract::ApiQuery,
    mailer::DevEmail,
    repo,
    routes::auth::normalize_email,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct LatestEmailQuery {
    /// Optional: only look at emails sent to this address.
    pub email: Option<String>,
}

/// `GET /dev/email-logs/latest[?email=jamesbond@example.com]`
/// Returns the latest "sent" email, including the verification code.
pub async fn latest_email(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<LatestEmailQuery>,
) -> AppResult<Json<DevEmail>> {
    let recipient = query.email.as_deref().map(normalize_email);
    state
        .mailer
        .latest(recipient.as_deref())
        .map(Json)
        .ok_or_else(|| {
            AppError::NotFound("No emails sent yet. Call POST /auth/login first.".into())
        })
}

/// `POST /dev/reset` — delete all tasks, challenges and email logs (users are kept) and
/// clear every user's task cache, so the validation flow can be re-run from a clean slate.
pub async fn reset(State(state): State<AppState>) -> AppResult<Json<Value>> {
    let tasks = repo::tasks::delete_all(&state.db).await?;
    let emails = repo::email_logs::delete_all(&state.db).await?;
    let challenges = repo::challenges::delete_all(&state.db).await?;
    state.mailer.clear();
    for user in repo::users::list(&state.db).await? {
        state.cache.invalidate_user(user.id).await;
    }
    Ok(Json(json!({
        "message": "Development data reset (users kept)",
        "deleted": { "tasks": tasks, "email_logs": emails, "login_challenges": challenges }
    })))
}
