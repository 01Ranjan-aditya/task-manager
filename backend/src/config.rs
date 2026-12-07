use std::{env, str::FromStr};

use anyhow::{anyhow, Context};

/// Runtime configuration, read from environment variables (see `.env.example`).
#[derive(Debug, Clone)]
pub struct Config {
    /// `development` enables the seed and `/dev/*` endpoints.
    pub app_env: String,
    pub bind_addr: String,
    pub database_url: String,
    /// `None` → use the in-memory cache.
    pub redis_url: Option<String>,
    pub jwt_secret: String,
    pub jwt_ttl_minutes: i64,
    /// Key used to HMAC the one-time codes before they are stored.
    pub otp_secret: String,
    pub otp_ttl_seconds: i64,
    pub otp_max_attempts: i32,
    pub cache_ttl_seconds: u64,
    pub cors_origins: Vec<String>,
    pub seed_admin_password: String,
    pub seed_staff_password: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let jwt_secret = required("JWT_SECRET")?;
        if jwt_secret.len() < 32 {
            tracing::warn!("JWT_SECRET is shorter than 32 characters; use a long random value");
        }

        Ok(Self {
            app_env: optional("APP_ENV").unwrap_or_else(|| "development".into()),
            bind_addr: optional("BIND_ADDR").unwrap_or_else(|| "127.0.0.1:8080".into()),
            database_url: required("DATABASE_URL")?,
            redis_url: optional("REDIS_URL"),
            jwt_secret,
            jwt_ttl_minutes: parse_or("JWT_TTL_MINUTES", 60)?,
            otp_secret: required("OTP_SECRET")?,
            otp_ttl_seconds: parse_or("OTP_TTL_SECONDS", 300)?,
            otp_max_attempts: parse_or("OTP_MAX_ATTEMPTS", 5)?,
            cache_ttl_seconds: parse_or("CACHE_TTL_SECONDS", 60)?,
            cors_origins: optional("CORS_ORIGINS")
                .unwrap_or_else(|| "http://localhost:5173,http://127.0.0.1:5173".into())
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            seed_admin_password: optional("SEED_ADMIN_PASSWORD")
                .unwrap_or_else(|| "Admin@123".into()),
            seed_staff_password: optional("SEED_STAFF_PASSWORD")
                .unwrap_or_else(|| "Bond@007".into()),
        })
    }

    pub fn is_development(&self) -> bool {
        self.app_env.eq_ignore_ascii_case("development")
    }

    /// Fixed configuration for unit/integration tests (no env vars needed).
    pub fn for_tests() -> Self {
        Self {
            app_env: "development".into(),
            bind_addr: "127.0.0.1:0".into(),
            database_url: String::new(),
            redis_url: None,
            jwt_secret: "test-jwt-secret-that-is-at-least-32-characters".into(),
            jwt_ttl_minutes: 60,
            otp_secret: "test-otp-secret".into(),
            otp_ttl_seconds: 300,
            otp_max_attempts: 5,
            cache_ttl_seconds: 60,
            cors_origins: vec!["http://localhost:5173".into()],
            seed_admin_password: "Admin@123".into(),
            seed_staff_password: "Bond@007".into(),
        }
    }
}

fn optional(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn required(key: &str) -> anyhow::Result<String> {
    optional(key).with_context(|| format!("missing required environment variable {key}"))
}

fn parse_or<T>(key: &str, default: T) -> anyhow::Result<T>
where
    T: FromStr,
    T::Err: std::fmt::Display,
{
    match optional(key) {
        Some(raw) => raw
            .parse::<T>()
            .map_err(|e| anyhow!("invalid value for {key} ({raw}): {e}")),
        None => Ok(default),
    }
}
