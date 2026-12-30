-- `seq` orders messages and tool calls of one session on a single timeline.
CREATE TABLE messages (
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    id         TEXT NOT NULL,
    seq        INTEGER NOT NULL,
    role       TEXT NOT NULL CHECK (role IN ('user', 'assistant')),
    content    TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (session_id, id)
);

CREATE TABLE tool_calls (
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    id         TEXT NOT NULL,
    seq        INTEGER NOT NULL,
    name       TEXT NOT NULL,
    input      TEXT NOT NULL,
    output     TEXT NOT NULL DEFAULT '',
    status     TEXT NOT NULL CHECK (status IN ('running', 'ok', 'error', 'denied', 'stopped')),
    created_at INTEGER NOT NULL,
    PRIMARY KEY (session_id, id)
);
