-- Let the log hold `allow_auto`. SQLite cannot change a CHECK in place.
CREATE TABLE permission_requests_new (
    session_id    TEXT NOT NULL,
    id            TEXT NOT NULL,
    cwd           TEXT NOT NULL,
    tool          TEXT NOT NULL,
    input         TEXT NOT NULL,
    description   TEXT NOT NULL,
    session_scope TEXT,
    decision      TEXT CHECK (decision IN ('allow', 'allow_session', 'allow_auto', 'reject', 'cancelled')),
    requested_at  INTEGER NOT NULL,
    decided_at    INTEGER,
    PRIMARY KEY (session_id, id)
);
INSERT INTO permission_requests_new
    SELECT session_id, id, cwd, tool, input, description, session_scope, decision,
           requested_at, decided_at
    FROM permission_requests;
DROP TABLE permission_requests;
ALTER TABLE permission_requests_new RENAME TO permission_requests;
