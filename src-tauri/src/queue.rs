//! Messages waiting for the agent to finish its turn.

use serde::Serialize;
use sqlx::SqlitePool;

use crate::{db, error::Result};

#[derive(Debug, Clone, PartialEq, Serialize, sqlx::FromRow)]
pub struct Queued {
    pub id: String,
    pub content: String,
}

pub async fn add(pool: &SqlitePool, session_id: &str, content: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO queued_messages (id, session_id, content, created_at)
         VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(session_id.to_owned())
    .bind(content.to_owned())
    .bind(db::now_ms())
    .execute(pool)
    .await?;
    Ok(())
}

/// Oldest first.
pub async fn list(pool: &SqlitePool, session_id: &str) -> Result<Vec<Queued>> {
    Ok(sqlx::query_as(
        "SELECT id, content FROM queued_messages WHERE session_id = ?1 ORDER BY rowid",
    )
    .bind(session_id.to_owned())
    .fetch_all(pool)
    .await?)
}

pub async fn remove(pool: &SqlitePool, session_id: &str, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM queued_messages WHERE session_id = ?1 AND id = ?2")
        .bind(session_id.to_owned())
        .bind(id.to_owned())
        .execute(pool)
        .await?;
    Ok(())
}

/// Removes and returns the oldest.
pub async fn take(pool: &SqlitePool, session_id: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(
        "DELETE FROM queued_messages WHERE rowid =
           (SELECT MIN(rowid) FROM queued_messages WHERE session_id = ?1)
         RETURNING content",
    )
    .bind(session_id.to_owned())
    .fetch_optional(pool)
    .await?)
}
