-- Tokens spent through Antro. No foreign key: totals outlive deleted sessions.
CREATE TABLE usage_records (
    session_id  TEXT NOT NULL,
    agent       TEXT NOT NULL,
    tokens_in   INTEGER NOT NULL,
    tokens_out  INTEGER NOT NULL,
    cost        REAL,
    recorded_at INTEGER NOT NULL
);
CREATE INDEX usage_by_agent ON usage_records(agent, recorded_at);
