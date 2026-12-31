-- Extra sign-ins of an agent, each in its own config folder. NULL means the CLI's own default.
CREATE TABLE accounts (
    id         TEXT PRIMARY KEY,
    agent      TEXT NOT NULL,
    name       TEXT NOT NULL,
    config_dir TEXT NOT NULL,
    UNIQUE (agent, name),
    UNIQUE (agent, config_dir)
);
ALTER TABLE projects ADD COLUMN account_id TEXT;
ALTER TABLE sessions ADD COLUMN account_id TEXT;
ALTER TABLE usage_records ADD COLUMN account_id TEXT;
