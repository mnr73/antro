CREATE TABLE projects (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    description     TEXT NOT NULL DEFAULT '',
    path            TEXT NOT NULL UNIQUE,
    preferred_agent TEXT,
    preferred_model TEXT,
    instructions    TEXT NOT NULL DEFAULT '',
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);

CREATE TABLE sessions (
    id                TEXT PRIMARY KEY,
    project_id        TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title             TEXT NOT NULL,
    agent             TEXT NOT NULL,
    provider          TEXT,
    model             TEXT,
    native_session_id TEXT,
    state             TEXT NOT NULL DEFAULT 'idle' CHECK (state IN (
        'initializing', 'idle', 'running', 'waiting_input',
        'waiting_approval', 'completed', 'failed', 'stopped')),
    cwd               TEXT NOT NULL,
    created_at        INTEGER NOT NULL,
    last_activity_at  INTEGER NOT NULL
);
CREATE INDEX sessions_by_project ON sessions(project_id);

CREATE TABLE session_repositories (
    session_id    TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    repo_path     TEXT NOT NULL,
    role          TEXT NOT NULL CHECK (role IN ('project', 'linked')),
    branch        TEXT,
    worktree_path TEXT,
    PRIMARY KEY (session_id, repo_path)
);

CREATE TABLE application_settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
