//! Persisted conversation history.

use serde::Serialize;
use sqlx::{Row, SqlitePool};

use crate::{
    db::now_ms,
    error::Result,
    events::{Role, ToolStatus},
};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Entry {
    Message {
        id: String,
        role: Role,
        content: String,
    },
    Tool {
        id: String,
        name: String,
        input: serde_json::Value,
        status: ToolStatus,
        output: String,
    },
}

const NEXT_SEQ: &str = "(SELECT COALESCE(MAX(seq), 0) + 1 FROM (
    SELECT seq FROM messages WHERE session_id = ?1
    UNION ALL SELECT seq FROM tool_calls WHERE session_id = ?1))";

fn role_name(role: Role) -> &'static str {
    match role {
        Role::User => "user",
        Role::Assistant => "assistant",
    }
}

fn status_name(status: ToolStatus) -> &'static str {
    match status {
        ToolStatus::Running => "running",
        ToolStatus::Ok => "ok",
        ToolStatus::Error => "error",
        ToolStatus::Denied => "denied",
        ToolStatus::Stopped => "stopped",
    }
}

fn parse_status(name: &str) -> ToolStatus {
    match name {
        "running" => ToolStatus::Running,
        "ok" => ToolStatus::Ok,
        "denied" => ToolStatus::Denied,
        "stopped" => ToolStatus::Stopped,
        _ => ToolStatus::Error,
    }
}

pub async fn add_message(
    db: &SqlitePool,
    session_id: &str,
    id: &str,
    role: Role,
    content: &str,
) -> Result<()> {
    let sql = format!(
        "INSERT OR REPLACE INTO messages (session_id, id, seq, role, content, created_at)
         VALUES (?1, ?2, {NEXT_SEQ}, ?3, ?4, ?5)"
    );
    // Only constants are interpolated.
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(session_id.to_owned())
        .bind(id.to_owned())
        .bind(role_name(role))
        .bind(content.to_owned())
        .bind(now_ms())
        .execute(db)
        .await?;
    Ok(())
}

pub async fn start_tool(
    db: &SqlitePool,
    session_id: &str,
    id: &str,
    name: &str,
    input: &serde_json::Value,
) -> Result<()> {
    let sql = format!(
        "INSERT OR REPLACE INTO tool_calls (session_id, id, seq, name, input, status, created_at)
         VALUES (?1, ?2, {NEXT_SEQ}, ?3, ?4, 'running', ?5)"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(session_id.to_owned())
        .bind(id.to_owned())
        .bind(name.to_owned())
        .bind(input.to_string())
        .bind(now_ms())
        .execute(db)
        .await?;
    Ok(())
}

pub async fn end_tool(
    db: &SqlitePool,
    session_id: &str,
    id: &str,
    status: ToolStatus,
    output: &str,
) -> Result<()> {
    sqlx::query("UPDATE tool_calls SET status = ?3, output = ?4 WHERE session_id = ?1 AND id = ?2")
        .bind(session_id.to_owned())
        .bind(id.to_owned())
        .bind(status_name(status))
        .bind(output.to_owned())
        .execute(db)
        .await?;
    Ok(())
}

/// Replaces what Antro has with the agent's own record.
pub async fn replace(db: &SqlitePool, session_id: &str, entries: &[Entry]) -> Result<()> {
    let mut tx = db.begin().await?;
    for table in ["messages", "tool_calls"] {
        let sql = format!("DELETE FROM {table} WHERE session_id = ?1");
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(session_id.to_owned())
            .execute(&mut *tx)
            .await?;
    }
    let now = now_ms();
    for (seq, entry) in (1_i64..).zip(entries) {
        match entry {
            Entry::Message { id, role, content } => {
                sqlx::query(
                    "INSERT OR REPLACE INTO messages
                         (session_id, id, seq, role, content, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                )
                .bind(session_id.to_owned())
                .bind(id.clone())
                .bind(seq)
                .bind(role_name(*role))
                .bind(content.clone())
                .bind(now)
                .execute(&mut *tx)
                .await?;
            }
            Entry::Tool {
                id,
                name,
                input,
                status,
                output,
            } => {
                sqlx::query(
                    "INSERT OR REPLACE INTO tool_calls
                         (session_id, id, seq, name, input, output, status, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                )
                .bind(session_id.to_owned())
                .bind(id.clone())
                .bind(seq)
                .bind(name.clone())
                .bind(input.to_string())
                .bind(output.clone())
                .bind(status_name(*status))
                .bind(now)
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    tx.commit().await?;
    Ok(())
}

pub async fn running_tools(db: &SqlitePool, session_id: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM tool_calls WHERE session_id = ?1 AND status = 'running' ORDER BY seq",
    )
    .bind(session_id.to_owned())
    .fetch_all(db)
    .await?)
}

pub async fn load(db: &SqlitePool, session_id: &str) -> Result<Vec<Entry>> {
    let rows = sqlx::query(
        "SELECT seq, 'message' AS kind, id, role AS name, content AS body, '' AS output, '' AS status
           FROM messages WHERE session_id = ?1
         UNION ALL
         SELECT seq, 'tool', id, name, input, output, status
           FROM tool_calls WHERE session_id = ?1
         ORDER BY seq",
    )
    .bind(session_id.to_owned())
    .fetch_all(db)
    .await?;
    rows.iter()
        .map(|row| {
            let id: String = row.try_get("id")?;
            let name: String = row.try_get("name")?;
            let body: String = row.try_get("body")?;
            Ok(if row.try_get::<String, _>("kind")? == "message" {
                Entry::Message {
                    id,
                    role: if name == "user" {
                        Role::User
                    } else {
                        Role::Assistant
                    },
                    content: body,
                }
            } else {
                Entry::Tool {
                    id,
                    name,
                    input: serde_json::from_str(&body).unwrap_or_default(),
                    status: parse_status(&row.try_get::<String, _>("status")?),
                    output: row.try_get("output")?,
                }
            })
        })
        .collect()
}
