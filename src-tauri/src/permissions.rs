//! The permission audit log. Antro only relays decisions; the agent enforces them.

use serde::Serialize;
use sqlx::SqlitePool;

use crate::{db::now_ms, error::Result, events::Decision};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRecord {
    pub session_id: String,
    pub request_id: String,
    pub cwd: String,
    pub tool: String,
    /// JSON text of the tool input.
    pub input: String,
    pub description: String,
    pub session_scope: Option<String>,
    /// `None` while still waiting.
    pub decision: Option<String>,
    pub requested_at: i64,
    pub decided_at: Option<i64>,
}

const SELECT: &str = "SELECT session_id, id AS request_id, cwd, tool, input, description,
    session_scope, decision, requested_at, decided_at FROM permission_requests";

fn decision_name(decision: Decision) -> &'static str {
    match decision {
        Decision::Allow => "allow",
        Decision::AllowSession => "allow_session",
        Decision::AllowAuto => "allow_auto",
        Decision::Reject => "reject",
        Decision::Cancelled => "cancelled",
    }
}

pub struct NewRequest<'a> {
    pub session_id: &'a str,
    pub request_id: &'a str,
    pub cwd: &'a str,
    pub tool: &'a str,
    pub input: &'a serde_json::Value,
    pub description: &'a str,
    pub session_scope: Option<&'a str>,
}

pub async fn record(db: &SqlitePool, new: NewRequest<'_>) -> Result<()> {
    sqlx::query(
        "INSERT INTO permission_requests
             (session_id, id, cwd, tool, input, description, session_scope, requested_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )
    .bind(new.session_id.to_owned())
    .bind(new.request_id.to_owned())
    .bind(new.cwd.to_owned())
    .bind(new.tool.to_owned())
    .bind(new.input.to_string())
    .bind(new.description.to_owned())
    .bind(new.session_scope.map(str::to_owned))
    .bind(now_ms())
    .execute(db)
    .await?;
    Ok(())
}

/// A decision is written once and never changed.
pub async fn decide(
    db: &SqlitePool,
    session_id: &str,
    request_id: &str,
    decision: Decision,
) -> Result<()> {
    sqlx::query(
        "UPDATE permission_requests SET decision = ?3, decided_at = ?4
         WHERE session_id = ?1 AND id = ?2 AND decision IS NULL",
    )
    .bind(session_id.to_owned())
    .bind(request_id.to_owned())
    .bind(decision_name(decision))
    .bind(now_ms())
    .execute(db)
    .await?;
    Ok(())
}

pub async fn pending(db: &SqlitePool) -> Result<Vec<PermissionRecord>> {
    let sql = format!("{SELECT} WHERE decision IS NULL ORDER BY requested_at");
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .fetch_all(db)
        .await?)
}

pub async fn recent(db: &SqlitePool) -> Result<Vec<PermissionRecord>> {
    let sql = format!("{SELECT} ORDER BY requested_at DESC LIMIT 200");
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .fetch_all(db)
        .await?)
}
