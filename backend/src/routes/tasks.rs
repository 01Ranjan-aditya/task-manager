use std::{collections::BTreeSet, time::Duration};

use axum::{extract::State, http::StatusCode, Json};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    auth::{AdminUser, AuthUser},
    cache::TaskCache,
    domain::{Priority, Role, TaskStatus},
    error::{AppError, AppResult},
    extract::{ApiJson, ApiPath},
    repo::{
        self,
        tasks::{NewTask, TaskChanges, TaskView},
    },
    routes::auth::normalize_email,
    state::AppState,
};

const MAX_TITLE_LEN: usize = 200;

// ---------- request / response models ----------

#[derive(Debug, Deserialize)]
pub struct CreateTaskRequest {
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub priority: Option<Priority>,
    #[serde(default)]
    pub status: Option<TaskStatus>,
}

#[derive(Debug, Serialize)]
pub struct TaskListResponse {
    pub tasks: Vec<TaskView>,
    pub total: usize,
}

#[derive(Debug, Deserialize)]
pub struct AssignTasksRequest {
    pub task_ids: Vec<Uuid>,
    /// Either the assignee's email (e.g. "jamesbond@example.com")...
    #[serde(default)]
    pub assignee_email: Option<String>,
    /// ...or their id.
    #[serde(default)]
    pub assignee_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct AssignTasksResponse {
    pub assigned_to: String,
    pub count: usize,
    pub tasks: Vec<TaskView>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTaskRequest {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub status: Option<TaskStatus>,
    #[serde(default)]
    pub priority: Option<Priority>,
}

/// What we cache per user. The `cache` block is added on top at response time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyTasksPayload {
    pub user: MyTasksUser,
    pub tasks: Vec<TaskView>,
    pub summary: MyTasksSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyTasksUser {
    pub email: String,
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyTasksSummary {
    pub total_assigned_tasks: usize,
}

#[derive(Debug, Serialize)]
pub struct CacheMeta {
    pub hit: bool,
    pub backend: &'static str,
    pub key: String,
    pub ttl_seconds: u64,
}

#[derive(Debug, Serialize)]
pub struct MyTasksResponse {
    #[serde(flatten)]
    pub payload: MyTasksPayload,
    pub cache: CacheMeta,
}

// ---------- handlers ----------

/// `POST /tasks` — admin only (enforced by the `AdminUser` extractor → 403 for staff).
pub async fn create_task(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    ApiJson(req): ApiJson<CreateTaskRequest>,
) -> AppResult<(StatusCode, Json<TaskView>)> {
    let title = req.title.trim();
    if title.is_empty() {
        return Err(AppError::BadRequest("title is required".into()));
    }
    if title.chars().count() > MAX_TITLE_LEN {
        return Err(AppError::BadRequest(format!(
            "title must be at most {MAX_TITLE_LEN} characters"
        )));
    }
    let description = req.description.as_deref().unwrap_or("").trim();

    let id = repo::tasks::insert(
        &state.db,
        NewTask {
            title,
            description,
            status: req.status.unwrap_or(TaskStatus::Todo),
            priority: req.priority.unwrap_or(Priority::Medium),
            created_by_id: admin.id,
        },
    )
    .await?;

    let task = repo::tasks::find_view(&state.db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("task {id} vanished right after insert"))?;
    Ok((StatusCode::CREATED, Json(task)))
}

/// `GET /tasks` — admin only. All tasks, for the admin screen.
pub async fn list_tasks(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
) -> AppResult<Json<TaskListResponse>> {
    let tasks = repo::tasks::list_all(&state.db).await?;
    Ok(Json(TaskListResponse {
        total: tasks.len(),
        tasks,
    }))
}

/// `POST /tasks/assign` — admin only. Assigns the selected tasks to one user and
/// invalidates the cache of the new assignee **and** of anyone who previously held them.
pub async fn assign_tasks(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
    ApiJson(req): ApiJson<AssignTasksRequest>,
) -> AppResult<Json<AssignTasksResponse>> {
    // De-duplicate while keeping a stable order.
    let task_ids: Vec<Uuid> = req
        .task_ids
        .iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if task_ids.is_empty() {
        return Err(AppError::BadRequest("task_ids must not be empty".into()));
    }

    let assignee = match (req.assignee_id, req.assignee_email.as_deref()) {
        (Some(id), _) => repo::users::find_by_id(&state.db, id).await?,
        (None, Some(email)) => {
            repo::users::find_by_email(&state.db, &normalize_email(email)).await?
        }
        (None, None) => {
            return Err(AppError::BadRequest(
                "provide assignee_email or assignee_id".into(),
            ))
        }
    }
    .ok_or_else(|| AppError::NotFound("Assignee not found".into()))?;

    // Lock the rows, check they all exist, update — all in one transaction.
    let mut tx = state.db.begin().await?;
    let current = repo::tasks::lock_for_assignment(&mut tx, &task_ids).await?;
    if current.len() != task_ids.len() {
        let found: BTreeSet<Uuid> = current.iter().map(|(id, _)| *id).collect();
        let missing: Vec<String> = task_ids
            .iter()
            .filter(|id| !found.contains(*id))
            .map(Uuid::to_string)
            .collect();
        return Err(AppError::NotFound(format!(
            "Tasks not found: {}",
            missing.join(", ")
        )));
    }
    repo::tasks::set_assignee(&mut tx, &task_ids, assignee.id).await?;
    tx.commit().await?;

    // Invalidate after commit so a concurrent reader can't re-cache the old state
    // from a transaction that hasn't committed yet.
    let mut affected: BTreeSet<Uuid> = current.iter().filter_map(|(_, prev)| *prev).collect();
    affected.insert(assignee.id);
    for user_id in affected {
        state.cache.invalidate_user(user_id).await;
    }

    let tasks = repo::tasks::list_by_ids(&state.db, &task_ids).await?;
    Ok(Json(AssignTasksResponse {
        assigned_to: assignee.email,
        count: tasks.len(),
        tasks,
    }))
}

/// `PATCH /tasks/:id` — admins may change any field; the assignee may change only the status.
/// Invalidates the assignee's cache.
pub async fn update_task(
    State(state): State<AppState>,
    user: AuthUser,
    ApiPath(task_id): ApiPath<Uuid>,
    ApiJson(req): ApiJson<UpdateTaskRequest>,
) -> AppResult<Json<TaskView>> {
    let assignee = repo::tasks::find_assignee(&state.db, task_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Task not found".into()))?;

    if !user.is_admin() {
        if assignee != Some(user.id) {
            return Err(AppError::Forbidden(
                "You can only update tasks assigned to you".into(),
            ));
        }
        if req.title.is_some() || req.description.is_some() || req.priority.is_some() {
            return Err(AppError::Forbidden(
                "Staff can only change the status of their tasks".into(),
            ));
        }
    }

    let title = match req.title.as_deref().map(str::trim) {
        Some("") => return Err(AppError::BadRequest("title cannot be empty".into())),
        Some(t) if t.chars().count() > MAX_TITLE_LEN => {
            return Err(AppError::BadRequest(format!(
                "title must be at most {MAX_TITLE_LEN} characters"
            )))
        }
        other => other.map(str::to_string),
    };
    let changes = TaskChanges {
        title,
        description: req.description.map(|d| d.trim().to_string()),
        status: req.status,
        priority: req.priority,
    };

    if !repo::tasks::update(&state.db, task_id, &changes).await? {
        return Err(AppError::NotFound("Task not found".into()));
    }
    if let Some(assignee_id) = assignee {
        state.cache.invalidate_user(assignee_id).await;
    }

    let task = repo::tasks::find_view(&state.db, task_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Task not found".into()))?;
    Ok(Json(task))
}

/// `GET /tasks/view-my-tasks` — tasks assigned to the caller, cached per user.
///
/// 1st call: cache miss → read from Postgres → store in cache → `cache.hit = false`.
/// 2nd call: served from cache without touching the database → `cache.hit = true`.
/// Assigning/updating tasks deletes the affected user's key, so the next call is a miss again.
pub async fn view_my_tasks(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<MyTasksResponse>> {
    let key = TaskCache::my_tasks_key(user.id);
    let ttl = Duration::from_secs(state.config.cache_ttl_seconds);
    let meta = |hit: bool| CacheMeta {
        hit,
        backend: state.cache.backend_name(),
        key: key.clone(),
        ttl_seconds: ttl.as_secs(),
    };

    if let Some(raw) = state.cache.get(&key).await {
        match serde_json::from_str::<MyTasksPayload>(&raw) {
            Ok(payload) => {
                return Ok(Json(MyTasksResponse {
                    payload,
                    cache: meta(true),
                }))
            }
            Err(err) => {
                tracing::warn!(error = %err, key, "corrupt cache entry; reloading from database");
                state.cache.invalidate(&key).await;
            }
        }
    }

    // Cache miss: build the response from the database.
    let db_user = repo::users::find_by_id(&state.db, user.id)
        .await?
        .ok_or_else(|| AppError::Unauthorized("User no longer exists".into()))?;
    let tasks = repo::tasks::list_assigned_to(&state.db, user.id).await?;
    let payload = MyTasksPayload {
        user: MyTasksUser {
            email: db_user.email.clone(),
            role: db_user.role()?,
        },
        summary: MyTasksSummary {
            total_assigned_tasks: tasks.len(),
        },
        tasks,
    };

    let serialized = serde_json::to_string(&payload).map_err(anyhow::Error::from)?;
    state.cache.set(&key, serialized, ttl).await;

    Ok(Json(MyTasksResponse {
        payload,
        cache: meta(false),
    }))
}
