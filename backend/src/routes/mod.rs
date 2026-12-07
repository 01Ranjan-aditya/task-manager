pub mod auth;
pub mod dev;
pub mod seed;
pub mod tasks;
pub mod users;

use axum::{
    routing::{get, patch, post},
    Json, Router,
};
use serde_json::{json, Value};

use crate::state::AppState;

pub fn router(state: AppState) -> Router {
    let mut router = Router::new()
        .route("/health", get(health))
        // Authentication (2 steps: password → emailed code → JWT)
        .route("/auth/login", post(auth::login))
        .route("/auth/verify-2fa", post(auth::verify_2fa))
        // Tasks
        .route("/tasks", post(tasks::create_task).get(tasks::list_tasks))
        .route("/tasks/assign", post(tasks::assign_tasks))
        .route("/tasks/view-my-tasks", get(tasks::view_my_tasks))
        .route("/tasks/:id", patch(tasks::update_task))
        // Users (admin: used to pick an assignee)
        .route("/users", get(users::list_users));

    // Seed + dev helpers only exist when APP_ENV=development.
    if state.config.is_development() {
        router = router
            .route("/seed/users", post(seed::seed_users))
            .route("/dev/email-logs/latest", get(dev::latest_email))
            .route("/dev/reset", post(dev::reset));
    }

    router.with_state(state)
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}
