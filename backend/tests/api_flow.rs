//! Integration tests: drive the real router (all middleware, extractors and SQL) against
//! a throw-away Postgres database. `#[sqlx::test]` creates a fresh database per test,
//! runs the migrations and drops it afterwards. Needs DATABASE_URL pointing at a Postgres
//! server where the user may create databases (the docker-compose one works).

use std::sync::Arc;

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use task_api::{build_app, cache::TaskCache, config::Config, mailer::Mailer, AppState};
use tower::ServiceExt;

const ADMIN: (&str, &str) = ("admin@example.com", "Admin@123");
const BOND: (&str, &str) = ("jamesbond@example.com", "Bond@007");

fn test_app(pool: PgPool) -> Router {
    build_app(AppState {
        db: pool,
        cache: TaskCache::memory(),
        mailer: Mailer::default(),
        config: Arc::new(Config::for_tests()),
    })
}

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let request = match body {
        Some(body) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };

    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    (status, value)
}

async fn seed(app: &Router) {
    let (status, body) = call(app, "POST", "/seed/users", None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

/// Step 1 of login. Returns the challenge id and asserts no token was issued.
async fn start_login(app: &Router, (email, password): (&str, &str)) -> String {
    let (status, body) = call(
        app,
        "POST",
        "/auth/login",
        None,
        Some(json!({ "email": email, "password": password })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body.get("access_token").is_none(),
        "login must not return a JWT"
    );
    body["login_challenge_id"].as_str().unwrap().to_string()
}

async fn latest_code(app: &Router, email: &str) -> String {
    let (status, body) = call(
        app,
        "GET",
        &format!("/dev/email-logs/latest?email={email}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["code"].as_str().unwrap().to_string()
}

async fn verify(app: &Router, challenge_id: &str, code: &str) -> (StatusCode, Value) {
    call(
        app,
        "POST",
        "/auth/verify-2fa",
        None,
        Some(json!({ "login_challenge_id": challenge_id, "code": code })),
    )
    .await
}

async fn login(app: &Router, creds: (&str, &str)) -> String {
    let challenge = start_login(app, creds).await;
    let code = latest_code(app, creds.0).await;
    let (status, body) = verify(app, &challenge, &code).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["access_token"].as_str().unwrap().to_string()
}

async fn create_task(
    app: &Router,
    token: &str,
    title: &str,
    priority: &str,
) -> (StatusCode, Value) {
    call(
        app,
        "POST",
        "/tasks",
        Some(token),
        Some(json!({ "title": title, "description": "test", "priority": priority })),
    )
    .await
}

fn wrong_code(code: &str) -> &'static str {
    if code == "000000" {
        "111111"
    } else {
        "000000"
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn full_validation_workflow(pool: PgPool) {
    let app = test_app(pool);

    // 1. Create Admin and James Bond.
    seed(&app).await;

    // 2-4. Admin logs in with 2FA.
    let admin = login(&app, ADMIN).await;

    // 5. Exactly 5 tasks.
    let mut ids = Vec::new();
    for (i, priority) in ["high", "medium", "low", "medium", "low"]
        .iter()
        .enumerate()
    {
        let (status, body) =
            create_task(&app, &admin, &format!("Mission {}", i + 1), priority).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        ids.push(body["id"].as_str().unwrap().to_string());
    }
    let (_, all) = call(&app, "GET", "/tasks", Some(&admin), None).await;
    assert_eq!(all["total"], 5);

    // 6. Exactly 3 assigned to James Bond.
    let (status, body) = call(
        &app,
        "POST",
        "/tasks/assign",
        Some(&admin),
        Some(json!({ "task_ids": &ids[..3], "assignee_email": BOND.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["count"], 3);

    // 7-8. James Bond logs in with 2FA.
    let bond = login(&app, BOND).await;

    // 9. James Bond cannot create tasks.
    let (status, body) = create_task(&app, &bond, "Rogue task", "high").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["error"], "forbidden");

    // ...nor assign them.
    let (status, _) = call(
        &app,
        "POST",
        "/tasks/assign",
        Some(&bond),
        Some(json!({ "task_ids": &ids[3..], "assignee_email": BOND.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 10. Exactly his 3 tasks, first call from the database.
    let (status, first) = call(&app, "GET", "/tasks/view-my-tasks", Some(&bond), None).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["user"]["email"], BOND.0);
    assert_eq!(first["user"]["role"], "staff");
    assert_eq!(first["summary"]["total_assigned_tasks"], 3);
    assert_eq!(first["cache"]["hit"], false);
    let tasks = first["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 3);
    assert!(tasks.iter().all(|t| t["assigned_to"] == BOND.0));
    let priorities: Vec<&str> = tasks
        .iter()
        .map(|t| t["priority"].as_str().unwrap())
        .collect();
    assert_eq!(priorities, ["high", "medium", "low"]);

    // 11. Second call comes from the cache, with identical data.
    let (_, second) = call(&app, "GET", "/tasks/view-my-tasks", Some(&bond), None).await;
    assert_eq!(second["cache"]["hit"], true);
    assert_eq!(second["tasks"], first["tasks"]);

    // Admin has nothing assigned and must not see Bond's tasks.
    let (_, admin_view) = call(&app, "GET", "/tasks/view-my-tasks", Some(&admin), None).await;
    assert_eq!(admin_view["summary"]["total_assigned_tasks"], 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn assignment_invalidates_the_assignees_cache(pool: PgPool) {
    let app = test_app(pool);
    seed(&app).await;
    let admin = login(&app, ADMIN).await;
    let bond = login(&app, BOND).await;

    let (_, a) = create_task(&app, &admin, "A", "high").await;
    let (_, b) = create_task(&app, &admin, "B", "low").await;
    call(
        &app,
        "POST",
        "/tasks/assign",
        Some(&admin),
        Some(json!({ "task_ids": [a["id"]], "assignee_email": BOND.0 })),
    )
    .await;

    let (_, r1) = call(&app, "GET", "/tasks/view-my-tasks", Some(&bond), None).await;
    let (_, r2) = call(&app, "GET", "/tasks/view-my-tasks", Some(&bond), None).await;
    assert_eq!(
        (r1["cache"]["hit"].clone(), r2["cache"]["hit"].clone()),
        (json!(false), json!(true))
    );
    assert_eq!(r2["summary"]["total_assigned_tasks"], 1);

    // New assignment → cache invalidated → fresh data.
    call(
        &app,
        "POST",
        "/tasks/assign",
        Some(&admin),
        Some(json!({ "task_ids": [b["id"]], "assignee_email": BOND.0 })),
    )
    .await;
    let (_, r3) = call(&app, "GET", "/tasks/view-my-tasks", Some(&bond), None).await;
    assert_eq!(r3["cache"]["hit"], false);
    assert_eq!(r3["summary"]["total_assigned_tasks"], 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn status_update_invalidates_cache_and_staff_limits(pool: PgPool) {
    let app = test_app(pool);
    seed(&app).await;
    let admin = login(&app, ADMIN).await;
    let bond = login(&app, BOND).await;

    let (_, mine) = create_task(&app, &admin, "Mine", "high").await;
    let (_, not_mine) = create_task(&app, &admin, "Not mine", "low").await;
    call(
        &app,
        "POST",
        "/tasks/assign",
        Some(&admin),
        Some(json!({ "task_ids": [mine["id"]], "assignee_email": BOND.0 })),
    )
    .await;

    call(&app, "GET", "/tasks/view-my-tasks", Some(&bond), None).await; // warm cache
    let mine_uri = format!("/tasks/{}", mine["id"].as_str().unwrap());

    // Staff may change the status of their own task...
    let (status, body) = call(
        &app,
        "PATCH",
        &mine_uri,
        Some(&bond),
        Some(json!({ "status": "in_progress" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, view) = call(&app, "GET", "/tasks/view-my-tasks", Some(&bond), None).await;
    assert_eq!(
        view["cache"]["hit"], false,
        "update must invalidate the cache"
    );
    assert_eq!(view["tasks"][0]["status"], "in_progress");

    // ...but not its title, and not someone else's task.
    let (status, _) = call(
        &app,
        "PATCH",
        &mine_uri,
        Some(&bond),
        Some(json!({ "title": "Renamed" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let not_mine_uri = format!("/tasks/{}", not_mine["id"].as_str().unwrap());
    let (status, _) = call(
        &app,
        "PATCH",
        &not_mine_uri,
        Some(&bond),
        Some(json!({ "status": "done" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "./migrations")]
async fn wrong_password_is_rejected(pool: PgPool) {
    let app = test_app(pool);
    seed(&app).await;
    let (status, body) = call(
        &app,
        "POST",
        "/auth/login",
        None,
        Some(json!({ "email": ADMIN.0, "password": "nope" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body.get("login_challenge_id").is_none());

    let (status, _) = call(
        &app,
        "POST",
        "/auth/login",
        None,
        Some(json!({ "email": "nobody@example.com", "password": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn incorrect_code_is_rejected(pool: PgPool) {
    let app = test_app(pool);
    seed(&app).await;
    let challenge = start_login(&app, ADMIN).await;
    let code = latest_code(&app, ADMIN.0).await;

    let (status, body) = verify(&app, &challenge, wrong_code(&code)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert!(body.get("access_token").is_none());

    // The real code still works afterwards (only 1 of 5 attempts used).
    let (status, _) = verify(&app, &challenge, &code).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test(migrations = "./migrations")]
async fn reused_code_is_rejected(pool: PgPool) {
    let app = test_app(pool);
    seed(&app).await;
    let challenge = start_login(&app, BOND).await;
    let code = latest_code(&app, BOND.0).await;

    let (status, _) = verify(&app, &challenge, &code).await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = verify(&app, &challenge, &code).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
}

#[sqlx::test(migrations = "./migrations")]
async fn expired_code_is_rejected(pool: PgPool) {
    let app = test_app(pool.clone());
    seed(&app).await;
    let challenge = start_login(&app, BOND).await;
    let code = latest_code(&app, BOND.0).await;

    // Simulate the 5 minutes passing.
    sqlx::query(
        "UPDATE login_challenges SET expires_at = now() - interval '1 second' WHERE id = $1::uuid",
    )
    .bind(&challenge)
    .execute(&pool)
    .await
    .unwrap();

    let (status, body) = verify(&app, &challenge, &code).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert!(body["message"].as_str().unwrap().contains("expired"));
}

#[sqlx::test(migrations = "./migrations")]
async fn too_many_wrong_codes_locks_the_challenge(pool: PgPool) {
    let app = test_app(pool);
    seed(&app).await;
    let challenge = start_login(&app, ADMIN).await;
    let code = latest_code(&app, ADMIN.0).await;

    for _ in 0..5 {
        verify(&app, &challenge, wrong_code(&code)).await;
    }
    // Even the right code is refused now.
    let (status, _) = verify(&app, &challenge, &code).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrations = "./migrations")]
async fn verification_code_is_not_stored_in_plain_text(pool: PgPool) {
    let app = test_app(pool.clone());
    seed(&app).await;
    let challenge = start_login(&app, ADMIN).await;
    let code = latest_code(&app, ADMIN.0).await;

    let (hash,): (String,) =
        sqlx::query_as("SELECT code_hash FROM login_challenges WHERE id = $1::uuid")
            .bind(&challenge)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_ne!(hash, code);
    assert!(!hash.contains(&code));

    let (logged,): (i64,) = sqlx::query_as("SELECT count(*) FROM email_logs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(logged, 1, "the email event is recorded");
}

#[sqlx::test(migrations = "./migrations")]
async fn protected_routes_require_a_valid_token(pool: PgPool) {
    let app = test_app(pool);
    let (status, _) = call(&app, "GET", "/tasks/view-my-tasks", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = call(&app, "GET", "/tasks/view-my-tasks", Some("garbage"), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = call(&app, "POST", "/tasks", None, Some(json!({ "title": "x" }))).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn invalid_input_returns_json_errors(pool: PgPool) {
    let app = test_app(pool);
    seed(&app).await;
    let admin = login(&app, ADMIN).await;

    // Malformed JSON → 400 with the standard JSON error body (not axum's plain text).
    let request = Request::builder()
        .method("POST")
        .uri("/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{not valid json"))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).expect("error body must be JSON");
    assert_eq!(body["error"], "bad_request");

    // Valid JSON, invalid value → 422 validation_error.
    let (status, body) = call(
        &app,
        "POST",
        "/tasks",
        Some(&admin),
        Some(json!({ "title": "x", "priority": "urgent" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"], "validation_error");

    // Missing required field → 422.
    let (status, _) = call(&app, "POST", "/tasks", Some(&admin), Some(json!({}))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Blank title → 400 from our own validation.
    let (status, body) = call(
        &app,
        "POST",
        "/tasks",
        Some(&admin),
        Some(json!({ "title": "   " })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "bad_request");

    // Not a UUID in the URL → 400 JSON.
    let (status, body) = call(
        &app,
        "PATCH",
        "/tasks/not-a-uuid",
        Some(&admin),
        Some(json!({ "status": "done" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"], "bad_request");

    // Assigning a task id that doesn't exist → 404.
    let (status, body) = call(
        &app,
        "POST",
        "/tasks/assign",
        Some(&admin),
        Some(json!({ "task_ids": [uuid_nil()], "assignee_email": BOND.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

fn uuid_nil() -> String {
    "00000000-0000-0000-0000-000000000000".to_string()
}
