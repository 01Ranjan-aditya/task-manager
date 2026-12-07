//! Task management API.
//!
//! Layering (top to bottom):
//! - `routes`   – HTTP handlers: parse requests, check permissions, shape responses
//! - `auth`     – password hashing, OTP codes, JWTs and the `AuthUser`/`AdminUser` extractors
//! - `cache`    – per-user cache for `GET /tasks/view-my-tasks` (Redis or in-memory)
//! - `mailer`   – development mailer (console + email_logs table + in-memory outbox)
//! - `repo`     – all SQL lives here
//! - `domain`   – roles, task statuses and priorities
//! - `extract`  – JSON/path/query extractors whose errors use the API's JSON error format

pub mod auth;
pub mod cache;
pub mod config;
pub mod domain;
pub mod error;
pub mod extract;
pub mod mailer;
pub mod repo;
pub mod routes;
pub mod state;

use axum::{
    http::{header, HeaderValue, Method},
    Router,
};
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    trace::TraceLayer,
};

pub use state::AppState;

/// Build the full application (routes + middleware). Used by `main` and by the integration tests.
pub fn build_app(state: AppState) -> Router {
    let cors = cors_layer(&state.config.cors_origins);
    routes::router(state)
        .layer(TraceLayer::new_for_http())
        .layer(cors)
}

fn cors_layer(origins: &[String]) -> CorsLayer {
    let origins: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|origin| origin.parse::<HeaderValue>().ok())
        .collect();

    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::OPTIONS])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
}
