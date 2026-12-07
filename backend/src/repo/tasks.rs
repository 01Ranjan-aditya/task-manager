use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::domain::{Priority, TaskStatus};

/// A task as the API returns it: creator and assignee are resolved to emails.
/// Also the shape stored in the cache, hence `Deserialize`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, sqlx::FromRow)]
pub struct TaskView {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub status: String,
    pub priority: String,
    pub assigned_to: Option<String>,
    pub created_by: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub struct NewTask<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub status: TaskStatus,
    pub priority: Priority,
    pub created_by_id: Uuid,
}

#[derive(Debug, Default)]
pub struct TaskChanges {
    pub title: Option<String>,
    pub description: Option<String>,
    pub status: Option<TaskStatus>,
    pub priority: Option<Priority>,
}

const SELECT_VIEW: &str = "
    SELECT t.id, t.title, t.description, t.status, t.priority,
           a.email AS assigned_to, c.email AS created_by,
           t.created_at, t.updated_at
    FROM tasks t
    JOIN users c ON c.id = t.created_by_id
    LEFT JOIN users a ON a.id = t.assigned_to_id";

/// High → medium → low, then oldest first (stable, predictable output).
const ORDER_BY: &str = "
    ORDER BY CASE t.priority WHEN 'high' THEN 0 WHEN 'medium' THEN 1 ELSE 2 END,
             t.created_at, t.id";

pub async fn insert(db: &PgPool, task: NewTask<'_>) -> sqlx::Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO tasks (id, title, description, status, priority, created_by_id)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(task.title)
    .bind(task.description)
    .bind(task.status.as_str())
    .bind(task.priority.as_str())
    .bind(task.created_by_id)
    .execute(db)
    .await?;
    Ok(id)
}

pub async fn find_view(db: &PgPool, id: Uuid) -> sqlx::Result<Option<TaskView>> {
    sqlx::query_as::<_, TaskView>(&format!("{SELECT_VIEW} WHERE t.id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn list_all(db: &PgPool) -> sqlx::Result<Vec<TaskView>> {
    sqlx::query_as::<_, TaskView>(&format!("{SELECT_VIEW} {ORDER_BY}"))
        .fetch_all(db)
        .await
}

pub async fn list_assigned_to(db: &PgPool, user_id: Uuid) -> sqlx::Result<Vec<TaskView>> {
    sqlx::query_as::<_, TaskView>(&format!(
        "{SELECT_VIEW} WHERE t.assigned_to_id = $1 {ORDER_BY}"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await
}

pub async fn list_by_ids(db: &PgPool, ids: &[Uuid]) -> sqlx::Result<Vec<TaskView>> {
    sqlx::query_as::<_, TaskView>(&format!("{SELECT_VIEW} WHERE t.id = ANY($1) {ORDER_BY}"))
        .bind(ids.to_vec())
        .fetch_all(db)
        .await
}

/// Lock the given tasks for the rest of the transaction and return `(task_id, current_assignee)`.
/// Used by assignment so we know whose cache to invalidate.
pub async fn lock_for_assignment(
    conn: &mut PgConnection,
    ids: &[Uuid],
) -> sqlx::Result<Vec<(Uuid, Option<Uuid>)>> {
    sqlx::query_as::<_, (Uuid, Option<Uuid>)>(
        "SELECT id, assigned_to_id FROM tasks WHERE id = ANY($1) FOR UPDATE",
    )
    .bind(ids.to_vec())
    .fetch_all(&mut *conn)
    .await
}

pub async fn set_assignee(
    conn: &mut PgConnection,
    ids: &[Uuid],
    assignee_id: Uuid,
) -> sqlx::Result<u64> {
    let result =
        sqlx::query("UPDATE tasks SET assigned_to_id = $2, updated_at = now() WHERE id = ANY($1)")
            .bind(ids.to_vec())
            .bind(assignee_id)
            .execute(&mut *conn)
            .await?;
    Ok(result.rows_affected())
}

/// `Some(assignee)` if the task exists (assignee may itself be `None`), `None` if it doesn't.
pub async fn find_assignee(db: &PgPool, id: Uuid) -> sqlx::Result<Option<Option<Uuid>>> {
    let row =
        sqlx::query_as::<_, (Option<Uuid>,)>("SELECT assigned_to_id FROM tasks WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await?;
    Ok(row.map(|(assignee,)| assignee))
}

/// Partial update: only the fields that are `Some` change.
pub async fn update(db: &PgPool, id: Uuid, changes: &TaskChanges) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE tasks
            SET title       = COALESCE($2, title),
                description = COALESCE($3, description),
                status      = COALESCE($4, status),
                priority    = COALESCE($5, priority),
                updated_at  = now()
          WHERE id = $1",
    )
    .bind(id)
    .bind(changes.title.as_deref())
    .bind(changes.description.as_deref())
    .bind(changes.status.map(TaskStatus::as_str))
    .bind(changes.priority.map(Priority::as_str))
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Development helper used by `POST /dev/reset`.
pub async fn delete_all(db: &PgPool) -> sqlx::Result<u64> {
    Ok(sqlx::query("DELETE FROM tasks")
        .execute(db)
        .await?
        .rows_affected())
}
