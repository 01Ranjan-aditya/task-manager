use std::sync::Arc;

use sqlx::PgPool;

use crate::{cache::TaskCache, config::Config, mailer::Mailer};

/// Shared application state handed to every handler. Every field is cheap to clone
/// (pool handle, Arc, connection manager), which is what axum expects.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cache: TaskCache,
    pub mailer: Mailer,
    pub config: Arc<Config>,
}
