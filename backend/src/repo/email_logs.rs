use sqlx::PgPool;
use uuid::Uuid;

/// Persist an audit row for an outgoing email. No code or body is stored.
pub async fn insert(
    db: &PgPool,
    recipient: &str,
    subject: &str,
    template: &str,
    login_challenge_id: Option<Uuid>,
) -> sqlx::Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO email_logs (id, recipient, subject, template, login_challenge_id)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(recipient)
    .bind(subject)
    .bind(template)
    .bind(login_challenge_id)
    .execute(db)
    .await?;
    Ok(id)
}

pub async fn delete_all(db: &PgPool) -> sqlx::Result<u64> {
    Ok(sqlx::query("DELETE FROM email_logs")
        .execute(db)
        .await?
        .rows_affected())
}
