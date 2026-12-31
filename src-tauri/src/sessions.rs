//! Session records.

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::{
    db::now_ms,
    error::{Error, Result},
    events::SessionState,
    session_repos::Linked,
    worktrees::Setup,
};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub title: String,
    pub agent: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub approval: String,
    /// `None` for the agent's default sign-in. Fixed for the life of the session.
    pub account_id: Option<String>,
    pub native_session_id: Option<String>,
    pub state: String,
    pub cwd: String,
    pub created_at: i64,
    pub last_activity_at: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSession {
    pub project_id: String,
    pub agent: String,
    pub title: String,
    pub model: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
    /// Present to give the session its own worktree of the project's repository.
    #[serde(default)]
    pub worktree: Option<Setup>,
    /// Other folders the agent may work in.
    #[serde(default)]
    pub linked: Vec<Linked>,
}

/// A session just made, and anything about its setup the user should know.
#[derive(Debug, Serialize)]
pub struct Created {
    #[serde(flatten)]
    pub session: Session,
    pub warning: Option<String>,
}

const SELECT: &str = "SELECT s.id, s.project_id, p.name AS project_name, s.title, s.agent,
        s.model, s.effort, s.approval, s.account_id, s.native_session_id, s.state, s.cwd, s.created_at, s.last_activity_at
    FROM sessions s JOIN projects p ON p.id = s.project_id";

pub async fn list(db: &SqlitePool) -> Result<Vec<Session>> {
    let sql = format!("{SELECT} ORDER BY s.last_activity_at DESC");
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .fetch_all(db)
        .await?)
}

pub async fn get(db: &SqlitePool, id: &str) -> Result<Session> {
    let sql = format!("{SELECT} WHERE s.id = ?1");
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(id.to_owned())
        .fetch_optional(db)
        .await?
        .ok_or(Error::NotFound)
}

pub async fn create(db: &SqlitePool, new: NewSession) -> Result<Session> {
    let cwd: String = sqlx::query_scalar("SELECT path FROM projects WHERE id = ?1")
        .bind(new.project_id.clone())
        .fetch_optional(db)
        .await?
        .ok_or(Error::NotFound)?;
    let title = match new.title.trim() {
        "" => "New session".to_owned(),
        t => t.to_owned(),
    };
    let model = choice(new.model);
    let effort = choice(new.effort);
    let id = uuid::Uuid::new_v4().to_string();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO sessions (id, project_id, title, agent, model, cwd, created_at, last_activity_at, effort, account_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9)",
    )
    .bind(id.clone())
    .bind(new.project_id)
    .bind(title)
    .bind(new.agent)
    .bind(model)
    .bind(cwd.clone())
    .bind(now_ms())
    .bind(effort)
    .bind(choice(new.account_id))
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO session_repositories (session_id, repo_path, role) VALUES (?1, ?2, 'project')",
    )
    .bind(id.clone())
    .bind(cwd)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    get(db, &id).await
}

pub fn state_name(state: SessionState) -> &'static str {
    match state {
        SessionState::Initializing => "initializing",
        SessionState::Idle => "idle",
        SessionState::Running => "running",
        SessionState::WaitingInput => "waiting_input",
        SessionState::WaitingApproval => "waiting_approval",
        SessionState::Completed => "completed",
        SessionState::Failed => "failed",
        SessionState::Stopped => "stopped",
    }
}

pub async fn set_state(db: &SqlitePool, id: &str, state: SessionState) -> Result<()> {
    sqlx::query("UPDATE sessions SET state = ?2, last_activity_at = ?3 WHERE id = ?1")
        .bind(id.to_owned())
        .bind(state_name(state))
        .bind(now_ms())
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_native_id(db: &SqlitePool, id: &str, native: &str) -> Result<()> {
    sqlx::query("UPDATE sessions SET native_session_id = ?2 WHERE id = ?1")
        .bind(id.to_owned())
        .bind(native.to_owned())
        .execute(db)
        .await?;
    Ok(())
}

pub async fn native_ids(db: &SqlitePool) -> Result<std::collections::HashSet<String>> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT native_session_id FROM sessions WHERE native_session_id IS NOT NULL",
    )
    .fetch_all(db)
    .await?;
    Ok(ids.into_iter().collect())
}

/// Blank means "let the agent decide".
pub fn choice(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

pub async fn configure(
    db: &SqlitePool,
    id: &str,
    model: Option<String>,
    effort: Option<String>,
) -> Result<()> {
    sqlx::query("UPDATE sessions SET model = ?2, effort = ?3 WHERE id = ?1")
        .bind(id.to_owned())
        .bind(choice(model))
        .bind(choice(effort))
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_approval(db: &SqlitePool, id: &str, approval: &str) -> Result<()> {
    sqlx::query("UPDATE sessions SET approval = ?2 WHERE id = ?1")
        .bind(id.to_owned())
        .bind(approval.to_owned())
        .execute(db)
        .await?;
    Ok(())
}

pub async fn rename(db: &SqlitePool, id: &str, title: &str) -> Result<()> {
    let title = title.trim();
    if title.is_empty() {
        return Err(Error::Invalid("a session needs a title".into()));
    }
    let done = sqlx::query("UPDATE sessions SET title = ?2 WHERE id = ?1")
        .bind(id.to_owned())
        .bind(title.chars().take(200).collect::<String>())
        .execute(db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

pub async fn link(db: &SqlitePool, id: &str, native: &str, cwd: &str) -> Result<()> {
    sqlx::query("UPDATE sessions SET native_session_id = ?2, cwd = ?3 WHERE id = ?1")
        .bind(id.to_owned())
        .bind(native.to_owned())
        .bind(cwd.to_owned())
        .execute(db)
        .await?;
    Ok(())
}

pub async fn terminal_mark(db: &SqlitePool, id: &str) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT terminal_mark FROM sessions WHERE id = ?1")
            .bind(id.to_owned())
            .fetch_one(db)
            .await?,
    )
}

pub async fn set_terminal_mark(db: &SqlitePool, id: &str, mark: Option<&str>) -> Result<()> {
    sqlx::query("UPDATE sessions SET terminal_mark = ?2 WHERE id = ?1")
        .bind(id.to_owned())
        .bind(mark.map(str::to_owned))
        .execute(db)
        .await?;
    Ok(())
}

pub async fn delete(db: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM sessions WHERE id = ?1")
        .bind(id.to_owned())
        .execute(db)
        .await?;
    Ok(())
}

/// Nothing survives an app restart, so anything still marked busy was interrupted.
pub async fn recover(db: &SqlitePool) -> Result<()> {
    sqlx::query(
        "UPDATE sessions SET state = 'stopped'
         WHERE state IN ('initializing', 'running', 'waiting_input', 'waiting_approval')",
    )
    .execute(db)
    .await?;
    sqlx::query(
        "UPDATE permission_requests SET decision = 'cancelled', decided_at = ?1
         WHERE decision IS NULL",
    )
    .bind(now_ms())
    .execute(db)
    .await?;
    sqlx::query("UPDATE tool_calls SET status = 'stopped' WHERE status = 'running'")
        .execute(db)
        .await?;
    Ok(())
}
