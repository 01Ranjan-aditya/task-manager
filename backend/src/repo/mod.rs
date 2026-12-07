//! Data access. Every SQL statement in the app lives in this module, so handlers
//! never build queries themselves. Queries use runtime-checked `sqlx::query*`
//! functions (no DATABASE_URL is needed at compile time).

pub mod challenges;
pub mod email_logs;
pub mod tasks;
pub mod users;
