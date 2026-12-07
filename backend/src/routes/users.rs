use axum::{extract::State, Json};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    auth::AdminUser,
    domain::Role,
    error::AppResult,
    repo::{self, users::UserRow},
    state::AppState,
};

/// Public view of a user (never includes the password hash).
#[derive(Debug, Clone, Serialize)]
pub struct UserDto {
    pub id: Uuid,
    pub full_name: String,
    pub email: String,
    pub role: Role,
}

impl TryFrom<&UserRow> for UserDto {
    type Error = anyhow::Error;

    fn try_from(row: &UserRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            full_name: row.full_name.clone(),
            email: row.email.clone(),
            role: row.role()?,
        })
    }
}

#[derive(Debug, Serialize)]
pub struct UsersResponse {
    pub users: Vec<UserDto>,
}

/// `GET /users` — admin only. Lets the admin screen pick who to assign tasks to.
pub async fn list_users(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
) -> AppResult<Json<UsersResponse>> {
    let users = repo::users::list(&state.db)
        .await?
        .iter()
        .map(UserDto::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(UsersResponse { users }))
}
