use axum::{extract::State, Json};
use serde::Serialize;

use crate::{
    auth::password, domain::Role, error::AppResult, repo, routes::users::UserDto, state::AppState,
};

pub const ADMIN_EMAIL: &str = "admin@example.com";
pub const STAFF_EMAIL: &str = "jamesbond@example.com";

#[derive(Debug, Serialize)]
pub struct SeedCredential {
    pub email: &'static str,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct SeedResponse {
    pub users: Vec<UserDto>,
    /// Development convenience so the reviewer knows what to log in with.
    pub credentials: Vec<SeedCredential>,
}

/// `POST /seed/users` (development only) — create or reset Admin and James Bond.
/// Idempotent: calling it again just resets their names, roles and passwords.
pub async fn seed_users(State(state): State<AppState>) -> AppResult<Json<SeedResponse>> {
    let admin_password = state.config.seed_admin_password.clone();
    let staff_password = state.config.seed_staff_password.clone();

    let (admin_hash, staff_hash) = tokio::try_join!(
        password::hash(admin_password.clone()),
        password::hash(staff_password.clone())
    )?;

    let admin =
        repo::users::upsert(&state.db, "Admin", ADMIN_EMAIL, &admin_hash, Role::Admin).await?;
    let staff = repo::users::upsert(
        &state.db,
        "James Bond",
        STAFF_EMAIL,
        &staff_hash,
        Role::Staff,
    )
    .await?;

    tracing::info!("seeded users {ADMIN_EMAIL} and {STAFF_EMAIL}");

    Ok(Json(SeedResponse {
        users: vec![UserDto::try_from(&admin)?, UserDto::try_from(&staff)?],
        credentials: vec![
            SeedCredential {
                email: ADMIN_EMAIL,
                password: admin_password,
            },
            SeedCredential {
                email: STAFF_EMAIL,
                password: staff_password,
            },
        ],
    }))
}
