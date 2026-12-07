# Task Manager — Rust (Axum) + React

A small full-stack task management app with **email-based two-factor login**, **JWT auth**,
**role-based permissions** (admin / staff), **task assignment** and a **per-user Redis cache**
(with an in-memory fallback).

| Layer    | Tech |
|----------|------|
| Backend  | Rust 2021, Axum 0.7, Tokio, SQLx 0.8 (PostgreSQL), Argon2id, jsonwebtoken (HS256), Serde, Redis, tracing |
| Frontend | React 18 + TypeScript + Vite (no UI library) |
| Infra    | Docker Compose (PostgreSQL 16 + Redis 7), GitHub Actions CI |

---

## Project structure

```
.
├── docker-compose.yml          # Postgres + Redis
├── scripts/validate.sh         # Runs the whole required workflow with curl + jq
├── backend/
│   ├── .env.example
│   ├── migrations/             # SQL migrations (sqlx)
│   ├── src/
│   │   ├── main.rs             # startup: config, DB pool, migrations, cache, server
│   │   ├── lib.rs              # build_app(): routes + CORS + tracing middleware
│   │   ├── config.rs           # env vars → Config
│   │   ├── state.rs            # AppState shared by handlers
│   │   ├── error.rs            # AppError → HTTP status + JSON body
│   │   ├── extract.rs          # Json/Path/Query extractors that return JSON errors
│   │   ├── domain.rs           # Role, TaskStatus, Priority enums
│   │   ├── auth/
│   │   │   ├── password.rs     # Argon2id hashing (on the blocking thread pool)
│   │   │   ├── otp.rs          # 6-digit codes, HMAC-SHA256 hashing, constant-time verify
│   │   │   ├── jwt.rs          # issue / verify JWTs
│   │   │   └── extractors.rs   # AuthUser / AdminUser extractors (401 / 403)
│   │   ├── cache.rs            # Redis or in-memory per-user task cache
│   │   ├── mailer.rs           # dev mailer: console + email_logs table + in-memory outbox
│   │   ├── repo/               # ALL SQL lives here (users, tasks, challenges, email_logs)
│   │   └── routes/             # HTTP handlers (auth, tasks, users, seed, dev)
│   └── tests/api_flow.rs       # integration tests against a real Postgres
└── frontend/
    ├── .env.example
    └── src/
        ├── api/                # HTTP layer only: client.ts (fetch + JWT), auth.ts, tasks.ts, types.ts
        ├── auth/AuthContext.tsx# session state, token storage, auto-logout on 401
        ├── components/         # reusable UI: TaskTable, CreateTaskForm, Alert, ErrorMessage, ...
        └── pages/              # LoginPage (2 steps), AdminPage, StaffPage
```

---

## Prerequisites

- Rust stable (1.80+) — `rustup`
- Node.js 18+ and npm
- Docker (for Postgres + Redis). Without Docker, any local PostgreSQL works; Redis is optional.
- `curl` and `jq` for the validation script
- Optional: `sqlx-cli` (`cargo install sqlx-cli --no-default-features --features postgres`)

## Setup and run

### 1. Start PostgreSQL and Redis

```bash
docker compose up -d
```

### 2. Backend

```bash
cd backend
cp .env.example .env          # defaults work with docker-compose
cargo run                     # first build takes a few minutes
```

**Migrations** run automatically on startup (`sqlx::migrate!`). To run them by hand instead:

```bash
cd backend
sqlx migrate run              # uses DATABASE_URL from .env
```

The API listens on `http://localhost:8080`. On startup the logs show whether the cache is
`redis` or `memory`.

### 3. Seed users

```bash
curl -X POST http://localhost:8080/seed/users
```

| User       | Email                   | Password   | Role  |
|------------|-------------------------|------------|-------|
| Admin      | `admin@example.com`     | `Admin@123`| admin |
| James Bond | `jamesbond@example.com` | `Bond@007` | staff |

Seeding is idempotent (it upserts by email). `POST /dev/reset` deletes all tasks, login
challenges and email logs (users are kept), so you can re-run the workflow from scratch.

### 4. Frontend

```bash
cd frontend
cp .env.example .env          # VITE_API_URL=http://localhost:8080
npm install
npm run dev                   # http://localhost:5173
```

---

## Validation workflow

### Option A — one command

With the API running:

```bash
./scripts/validate.sh
```

It resets dev data, then runs steps 1–11 and fails loudly if any expectation isn't met
(no JWT from login, 403 for James Bond, exactly 3 tasks, `cache.hit` false → true).

### Option B — the frontend

1. Seed users (`curl -X POST http://localhost:8080/seed/users`).
2. Open http://localhost:5173, click **Admin** (fills the demo credentials), **Continue**.
3. Get the 6-digit code from the API console (`DEV EMAIL ... code=123456`) or click
   **Fetch code from dev email log**, then **Verify and sign in**.
4. Create 5 tasks with the form.
5. Tick 3 tasks, choose *James Bond*, click **Assign**.
6. **Log out**, sign in as **James Bond** with his 2FA code.
7. The staff screen shows exactly his 3 tasks and a `cache.hit = false` badge.
   Click **Refresh** → `cache.hit = true`.
8. Use **Create a task (admins only)** → a red *Permission denied (403 Forbidden)* message.

### Option C — curl, step by step

```bash
API=http://localhost:8080

# 1. Create users
curl -s -X POST $API/seed/users | jq

# 2. Start Admin login → returns login_challenge_id (no JWT)
curl -s -X POST $API/auth/login -H 'Content-Type: application/json' \
  -d '{"email":"admin@example.com","password":"Admin@123"}' | jq
# {"login_challenge_id":"…","expires_at":"…","message":"A verification code was sent to admin@example.com…"}

# 3. Read the code from the dev email log (or from the API console)
curl -s "$API/dev/email-logs/latest?email=admin@example.com" | jq '.code'

# 4. Verify → Admin JWT
ADMIN_TOKEN=$(curl -s -X POST $API/auth/verify-2fa -H 'Content-Type: application/json' \
  -d '{"login_challenge_id":"<id from step 2>","code":"<code from step 3>"}' | jq -r .access_token)

# 5. Create 5 tasks (repeat with different titles/priorities)
curl -s -X POST $API/tasks -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"title":"Mission 1","description":"…","priority":"high"}' | jq

# 6. Assign 3 of them to James Bond
curl -s -X POST $API/tasks/assign -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"task_ids":["<id1>","<id2>","<id3>"],"assignee_email":"jamesbond@example.com"}' | jq

# 7–8. Same login + verify for jamesbond@example.com / Bond@007 → $BOND_TOKEN

# 9. James Bond cannot create tasks → 403
curl -i -X POST $API/tasks -H "Authorization: Bearer $BOND_TOKEN" -H 'Content-Type: application/json' \
  -d '{"title":"Nope"}'
# HTTP/1.1 403 Forbidden
# {"error":"forbidden","message":"Only admins can perform this action. …"}

# 10–11. View his tasks twice → cache.hit false, then true
curl -s $API/tasks/view-my-tasks -H "Authorization: Bearer $BOND_TOKEN" | jq
curl -s $API/tasks/view-my-tasks -H "Authorization: Bearer $BOND_TOKEN" | jq '.cache'
```

### Final `GET /tasks/view-my-tasks` response (James Bond)

> **TODO before submitting:** replace this block with the real output from your run of
> `./scripts/validate.sh` (step 10). The structure below is what the API returns; ids and
> timestamps will differ.

```json
{
  "user": { "email": "jamesbond@example.com", "role": "staff" },
  "tasks": [
    { "id": "…", "title": "Mission 1", "description": "Task number 1", "status": "todo", "priority": "high",
      "assigned_to": "jamesbond@example.com", "created_by": "admin@example.com", "created_at": "…", "updated_at": "…" },
    { "id": "…", "title": "Mission 2", "description": "Task number 2", "status": "todo", "priority": "medium",
      "assigned_to": "jamesbond@example.com", "created_by": "admin@example.com", "created_at": "…", "updated_at": "…" },
    { "id": "…", "title": "Mission 3", "description": "Task number 3", "status": "todo", "priority": "low",
      "assigned_to": "jamesbond@example.com", "created_by": "admin@example.com", "created_at": "…", "updated_at": "…" }
  ],
  "summary": { "total_assigned_tasks": 3 },
  "cache": { "hit": false, "backend": "redis", "key": "tasks:view-my-tasks:user:…", "ttl_seconds": 60 }
}
```

The second call returns the same body with `"cache": { "hit": true, … }`.

---

## API

| Method | Path | Auth | Purpose |
|--------|------|------|---------|
| GET    | `/health` | – | Liveness check |
| POST   | `/seed/users` | – (dev only) | Create/reset Admin and James Bond |
| POST   | `/auth/login` | – | Check email + password, create a 2FA challenge, "email" a code. Returns `login_challenge_id`, **not** a JWT |
| GET    | `/dev/email-logs/latest?email=` | – (dev only) | Latest sent email incl. the code |
| POST   | `/auth/verify-2fa` | – | `{login_challenge_id, code}` → `{access_token, token_type, expires_in, user}` |
| POST   | `/tasks` | admin | Create a task `{title, description?, priority?, status?}` → 201 |
| GET    | `/tasks` | admin | All tasks (admin screen) |
| POST   | `/tasks/assign` | admin | `{task_ids: [...], assignee_email \| assignee_id}` |
| PATCH  | `/tasks/:id` | admin, or the assignee (status only) | Update a task; invalidates the assignee's cache |
| GET    | `/tasks/view-my-tasks` | any user | The caller's tasks + `summary` + `cache` metadata |
| GET    | `/users` | admin | Users list (to pick an assignee) |
| POST   | `/dev/reset` | – (dev only) | Delete tasks / challenges / email logs, clear caches |

Errors are always JSON: `{"error": "<code>", "message": "<human readable>"}` with
400 / 401 / 403 / 404 / 422 / 429 / 500. This includes malformed JSON (400), wrong field
values such as `"priority": "urgent"` (422) and invalid UUIDs in the URL (400): the
`ApiJson` / `ApiPath` / `ApiQuery` extractors in `src/extract.rs` convert axum's
plain-text rejections into the same JSON shape. `/seed/*` and `/dev/*` exist only when `APP_ENV=development`.

---

## How it works

### Two-factor login
1. `POST /auth/login` verifies the password with **Argon2id** (run on Tokio's blocking pool so it
   doesn't stall the async workers). Unknown email and wrong password return the same 401.
2. A random 6-digit code is generated with the OS CSPRNG. Only
   `HMAC-SHA256(OTP_SECRET, challenge_id ‖ code)` is stored in `login_challenges`, never the
   code itself. A plain SHA-256 of a 6-digit code could be brute-forced from a DB dump instantly;
   the secret key prevents that.
3. The "email" is written to the console, recorded in `email_logs` **without the code**
   (audit trail), and kept in an in-memory outbox that `/dev/email-logs/latest` reads.
4. `POST /auth/verify-2fa` rejects unknown, **expired** (5 min), **already used** and
   **incorrect** codes, and locks the challenge after 5 wrong attempts (429). The comparison is
   constant-time. "Use once" is enforced atomically:
   `UPDATE … SET consumed_at = now() WHERE id = $1 AND consumed_at IS NULL AND expires_at > now()`
   — if two requests race with the same code, only one can win.
5. Only then is a JWT issued (HS256, `sub`, `email`, `role`, `exp`).

### Roles and permissions
Handlers declare what they need through their arguments:

- `AuthUser` extractor → requires a valid Bearer JWT, else **401**.
- `AdminUser` extractor → requires role `admin`, else **403**.

Because extractors run before the JSON body is parsed, a staff user gets 403 on `POST /tasks`
regardless of the body. James Bond only ever sees his own tasks because
`view-my-tasks` filters by the user id **from the token**, not from anything the client sends.

### Caching
`GET /tasks/view-my-tasks` uses the key `tasks:view-my-tasks:user:<user_id>`:

- **Miss** → load user + tasks from Postgres → store JSON in the cache (TTL `CACHE_TTL_SECONDS`)
  → `cache.hit = false`.
- **Hit** → return the cached JSON with no DB query → `cache.hit = true`.
- **Invalidation**: `POST /tasks/assign` deletes the key of the new assignee *and* of anyone the
  tasks were taken from (after the transaction commits). `PATCH /tasks/:id` deletes the
  assignee's key. The TTL is only a safety net.

**Redis is used when `REDIS_URL` is reachable**; otherwise the API logs a warning and uses an
**in-memory cache**. Limitations of the in-memory cache: it lives in one process, is lost on
restart, and isn't shared between multiple API instances (an instance could serve stale data
after another instance invalidated its own copy). Redis has none of these problems.
Cache errors never fail a request; they are logged and treated as a miss.

### Data model
`users(id, full_name, email, hashed_password, role, created_at, updated_at)`,
`tasks(id, title, description, status, priority, created_by_id, assigned_to_id, created_at, updated_at)`,
`login_challenges(id, user_id, code_hash, expires_at, consumed_at, attempts, created_at)`,
`email_logs(id, recipient, subject, template, login_challenge_id, created_at)`.
Roles, statuses (`todo | in_progress | done`) and priorities (`low | medium | high`) are
CHECK-constrained text columns mirrored by Rust enums. IDs are UUIDs.

---

## Tests

```bash
docker compose up -d                 # tests need Postgres
cd backend
cargo test
```

- **Unit tests** (no DB): OTP generation/hashing, JWT round-trip/tampering/expiry, password
  hashing, in-memory cache TTL and invalidation, enum serialisation.
- **Integration tests** (`tests/api_flow.rs`): each test gets a fresh database from
  `#[sqlx::test]` (migrations applied automatically) and calls the real router:
  - full validation workflow (seed → 2FA logins → 5 tasks → assign 3 → 403 → 3 tasks → cache false/true)
  - login does not return a JWT; wrong password / unknown email → 401
  - incorrect, expired, reused codes rejected; lockout after 5 wrong codes
  - verification code is not stored in plain text; email event recorded
  - assignment and status updates invalidate the cache
  - malformed JSON, invalid values, bad UUIDs and unknown task ids return JSON errors (400/422/404)
  - staff can't edit other people's tasks or non-status fields; missing/invalid token → 401

`DATABASE_URL` must point to a Postgres user allowed to create databases (the compose user is).

Also: `cargo fmt --check`, `cargo clippy --all-targets`, `npm run build` (type-checks the
frontend). All run in GitHub Actions (`.github/workflows/ci.yml`).

---

## Design decisions and known limitations

- **Runtime-checked SQL** (`sqlx::query_as` instead of the `query!` macros) so the project builds
  without a live database or an offline query cache. Trade-off: SQL typos surface in tests, not
  at compile time.
- **Dev outbox in memory**: keeps the plaintext code out of the database, at the cost of losing
  unsent dev emails on restart (codes expire in 5 minutes anyway).
- **JWT in `sessionStorage`** on the frontend: simple, cleared when the tab closes; an httpOnly
  cookie would be safer against XSS in production.
- **Role in the JWT**: a role change takes effect when the token expires (60 min). No refresh
  tokens or logout-revocation list.
- **Timing**: an unknown email returns slightly faster than a wrong password (no Argon2 run),
  which in theory leaks whether an email exists. Rate limiting on `/auth/login` is not implemented.
- **Cache race**: a read that misses, then loses a race with an assignment, could re-cache
  slightly stale data; the TTL bounds this.

## Screenshots

_Add 2–3 screenshots here, e.g._ `docs/screenshots/login-2fa.png`, `docs/screenshots/admin.png`,
`docs/screenshots/staff-403.png`.
