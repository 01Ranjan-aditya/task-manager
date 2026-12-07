-- Initial schema for the task management API.
-- Roles, statuses and priorities are constrained strings (CHECK constraints),
-- mirrored by Rust enums in src/domain.rs.

CREATE TABLE users (
    id              UUID PRIMARY KEY,
    full_name       TEXT        NOT NULL,
    email           TEXT        NOT NULL UNIQUE,
    hashed_password TEXT        NOT NULL,
    role            TEXT        NOT NULL CHECK (role IN ('admin', 'staff')),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE tasks (
    id             UUID PRIMARY KEY,
    title          TEXT        NOT NULL CHECK (length(trim(title)) > 0),
    description    TEXT        NOT NULL DEFAULT '',
    status         TEXT        NOT NULL DEFAULT 'todo'
                               CHECK (status IN ('todo', 'in_progress', 'done')),
    priority       TEXT        NOT NULL DEFAULT 'medium'
                               CHECK (priority IN ('low', 'medium', 'high')),
    created_by_id  UUID        NOT NULL REFERENCES users (id) ON DELETE RESTRICT,
    assigned_to_id UUID        REFERENCES users (id) ON DELETE SET NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_tasks_assigned_to ON tasks (assigned_to_id);

-- One row per login attempt that passed the password check.
-- The 6-digit code is never stored: only an HMAC-SHA256 of it (keyed with OTP_SECRET).
CREATE TABLE login_challenges (
    id          UUID PRIMARY KEY,
    user_id     UUID        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    code_hash   TEXT        NOT NULL,
    expires_at  TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    attempts    INTEGER     NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_login_challenges_user ON login_challenges (user_id);

-- Audit record of every email the app "sent". Deliberately does NOT contain the code,
-- so nothing secret is persisted. The readable dev copy lives in the in-memory dev outbox.
CREATE TABLE email_logs (
    id                 UUID PRIMARY KEY,
    recipient          TEXT        NOT NULL,
    subject            TEXT        NOT NULL,
    template           TEXT        NOT NULL,
    login_challenge_id UUID        REFERENCES login_challenges (id) ON DELETE SET NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
