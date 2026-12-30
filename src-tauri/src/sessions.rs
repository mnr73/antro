//! Read side only; session lifecycle arrives with the adapters in Phase 2.

use serde::Serialize;
use sqlx::SqlitePool;

use crate::error::Result;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub title: String,
    pub agent: String,
    pub state: String,
    pub created_at: i64,
    pub last_activity_at: i64,
}

pub async fn list(db: &SqlitePool) -> Result<Vec<SessionSummary>> {
    Ok(sqlx::query_as(
        "SELECT s.id, s.project_id, p.name AS project_name, s.title, s.agent, s.state,
                s.created_at, s.last_activity_at
         FROM sessions s JOIN projects p ON p.id = s.project_id
         ORDER BY s.last_activity_at DESC",
    )
    .fetch_all(db)
    .await?)
}
