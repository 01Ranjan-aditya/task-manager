//! HS256 JWT access tokens. Issued only by `POST /auth/verify-2fa`.

use chrono::{Duration, Utc};
use jsonwebtoken::{
    decode, encode, errors::ErrorKind, DecodingKey, EncodingKey, Header, Validation,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{domain::Role, error::AppError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// User id.
    pub sub: Uuid,
    pub email: String,
    pub role: Role,
    pub iat: usize,
    pub exp: usize,
}

pub fn issue(
    secret: &str,
    ttl_minutes: i64,
    user_id: Uuid,
    email: &str,
    role: Role,
) -> anyhow::Result<String> {
    let now = Utc::now();
    let claims = Claims {
        sub: user_id,
        email: email.to_string(),
        role,
        iat: now.timestamp() as usize,
        exp: (now + Duration::minutes(ttl_minutes)).timestamp() as usize,
    };
    Ok(encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )?)
}

/// Validates signature, algorithm (HS256) and expiry.
pub fn verify(secret: &str, token: &str) -> Result<Claims, AppError> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|e| match e.kind() {
        ErrorKind::ExpiredSignature => {
            AppError::Unauthorized("Access token has expired. Please log in again.".into())
        }
        _ => AppError::Unauthorized("Invalid access token".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "unit-test-secret-unit-test-secret";

    #[test]
    fn round_trip() {
        let id = Uuid::new_v4();
        let token = issue(SECRET, 60, id, "jamesbond@example.com", Role::Staff).unwrap();
        let claims = verify(SECRET, &token).unwrap();
        assert_eq!(claims.sub, id);
        assert_eq!(claims.role, Role::Staff);
        assert_eq!(claims.email, "jamesbond@example.com");
    }

    #[test]
    fn rejects_wrong_secret_and_garbage() {
        let token = issue(SECRET, 60, Uuid::new_v4(), "a@b.c", Role::Admin).unwrap();
        assert!(verify("another-secret-another-secret-xx", &token).is_err());
        assert!(verify(SECRET, "not-a-jwt").is_err());
    }

    #[test]
    fn rejects_expired_tokens() {
        // Expired well beyond the default 60s leeway.
        let token = issue(SECRET, -10, Uuid::new_v4(), "a@b.c", Role::Admin).unwrap();
        assert!(matches!(
            verify(SECRET, &token),
            Err(AppError::Unauthorized(_))
        ));
    }
}
