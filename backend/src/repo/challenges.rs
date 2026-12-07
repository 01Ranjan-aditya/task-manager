use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ChallengeRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub code_hash: String,
    pub expires_at: DateTime<Utc>,
    pub consumed_at: Option<DateTime<Utc>>,
    pub attempts: i32,
    pub created_at: DateTime<Utc>,
}

pub async fn insert(
    db: &PgPool,
    id: Uuid,
    user_id: Uuid,
    code_hash: &str,
    expires_at: DateTime<Utc>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO login_challenges (id, user_id, code_hash, expires_at)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(user_id)
    .bind(code_hash)
    .bind(expires_at)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn find(db: &PgPool, id: Uuid) -> sqlx::Result<Option<ChallengeRow>> {
    sqlx::query_as::<_, ChallengeRow>(
        "SELECT id, user_id, code_hash, expires_at, consumed_at, attempts, created_at
         FROM login_challenges WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Increment the failed-attempt counter and return the new value.
pub async fn record_failed_attempt(db: &PgPool, id: Uuid) -> sqlx::Result<i32> {
    let (attempts,) = sqlx::query_as::<_, (i32,)>(
        "UPDATE login_challenges SET attempts = attempts + 1 WHERE id = $1 RETURNING attempts",
    )
    .bind(id)
    .fetch_one(db)
    .await?;
    Ok(attempts)
}

/// Mark the challenge as used. Atomic: only one concurrent request can win, so a code
/// can never be exchanged for two JWTs. Returns `false` if it was already used or expired.
pub async fn consume(db: &PgPool, id: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE login_challenges
            SET consumed_at = now()
          WHERE id = $1 AND consumed_at IS NULL AND expires_at > now()",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn delete_all(db: &PgPool) -> sqlx::Result<u64> {
    Ok(sqlx::query("DELETE FROM login_challenges")
        .execute(db)
        .await?
        .rows_affected())
}
