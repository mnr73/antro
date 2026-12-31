//! Token counts per turn, as the agents report them.

use serde::Serialize;
use sqlx::SqlitePool;

use crate::{db::now_ms, error::Result};

const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, Default, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub turns: i64,
    pub tokens_in: i64,
    pub tokens_out: i64,
    pub cost: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageSummary {
    pub last_day: Totals,
    pub last_week: Totals,
    pub all_time: Totals,
}

pub async fn record(
    db: &SqlitePool,
    session_id: &str,
    agent: &str,
    account: Option<&str>,
    tokens_in: u64,
    tokens_out: u64,
    cost: Option<f64>,
) -> Result<()> {
    // Local commands report an empty turn.
    if tokens_in == 0 && tokens_out == 0 {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO usage_records (session_id, agent, tokens_in, tokens_out, cost, recorded_at, account_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )
    .bind(session_id.to_owned())
    .bind(agent.to_owned())
    .bind(i64::try_from(tokens_in).unwrap_or(i64::MAX))
    .bind(i64::try_from(tokens_out).unwrap_or(i64::MAX))
    .bind(cost)
    .bind(now_ms())
    .bind(account.map(str::to_owned))
    .execute(db)
    .await?;
    Ok(())
}

async fn since(db: &SqlitePool, agent: &str, account: Option<&str>, from: i64) -> Result<Totals> {
    Ok(sqlx::query_as(
        "SELECT COUNT(*) AS turns,
                COALESCE(SUM(tokens_in), 0) AS tokens_in,
                COALESCE(SUM(tokens_out), 0) AS tokens_out,
                TOTAL(cost) AS cost
         FROM usage_records WHERE agent = ?1 AND recorded_at >= ?2 AND account_id IS ?3",
    )
    .bind(agent.to_owned())
    .bind(from)
    .bind(account.map(str::to_owned))
    .fetch_one(db)
    .await?)
}

pub async fn summary(db: &SqlitePool, agent: &str, account: Option<&str>) -> Result<UsageSummary> {
    let now = now_ms();
    Ok(UsageSummary {
        last_day: since(db, agent, account, now - DAY_MS).await?,
        last_week: since(db, agent, account, now - 7 * DAY_MS).await?,
        all_time: since(db, agent, account, 0).await?,
    })
}

/// What Antro itself counted for one session.
#[derive(Debug, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SessionTotals {
    pub tokens_in: i64,
    pub tokens_out: i64,
    pub cost: Option<f64>,
    pub messages: i64,
    pub tool_calls: i64,
}

pub async fn session(db: &SqlitePool, session_id: &str) -> Result<SessionTotals> {
    Ok(sqlx::query_as(
        "SELECT COALESCE(SUM(tokens_in), 0) AS tokens_in,
                COALESCE(SUM(tokens_out), 0) AS tokens_out,
                SUM(cost) AS cost,
                (SELECT COUNT(*) FROM messages WHERE session_id = ?1) AS messages,
                (SELECT COUNT(*) FROM tool_calls WHERE session_id = ?1) AS tool_calls
         FROM usage_records WHERE session_id = ?1",
    )
    .bind(session_id.to_owned())
    .fetch_one(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sums_per_agent_and_skips_empty_turns() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(&dir.path().join("antro.db")).await.unwrap();
        record(&pool, "s", "claude", None, 10, 2, Some(0.5))
            .await
            .unwrap();
        record(&pool, "s", "claude", None, 5, 1, None)
            .await
            .unwrap();
        record(&pool, "s", "claude", None, 0, 0, Some(0.0))
            .await
            .unwrap();
        record(&pool, "s", "other", None, 100, 1, None)
            .await
            .unwrap();
        let totals = summary(&pool, "claude", None).await.unwrap().last_day;
        assert_eq!(
            (totals.turns, totals.tokens_in, totals.tokens_out),
            (2, 15, 3)
        );
        assert!((totals.cost - 0.5).abs() < f64::EPSILON);
    }
}
