-- Audit log: deliberately no foreign key, so decisions outlive deleted sessions.
CREATE TABLE permission_requests (
    session_id    TEXT NOT NULL,
    id            TEXT NOT NULL,
    cwd           TEXT NOT NULL,
    tool          TEXT NOT NULL,
    input         TEXT NOT NULL,
    description   TEXT NOT NULL,
    session_scope TEXT,
    decision      TEXT CHECK (decision IN ('allow', 'allow_session', 'reject', 'cancelled')),
    requested_at  INTEGER NOT NULL,
    decided_at    INTEGER,
    PRIMARY KEY (session_id, id)
);
