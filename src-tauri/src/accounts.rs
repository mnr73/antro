//! Extra sign-ins. An account is only a folder the CLI is pointed at; signing in, and the
//! credentials that result, belong to the CLI (ADR 0003).

use std::path::{Path, PathBuf};

use serde::Serialize;
use sqlx::SqlitePool;

use crate::error::{Error, Result};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub agent: String,
    pub name: String,
    pub config_dir: String,
}

const SELECT: &str = "SELECT id, agent, name, config_dir FROM accounts";

pub async fn list(db: &SqlitePool) -> Result<Vec<Account>> {
    let sql = format!("{SELECT} ORDER BY name COLLATE NOCASE");
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .fetch_all(db)
        .await?)
}

pub async fn get(db: &SqlitePool, id: &str) -> Result<Account> {
    let sql = format!("{SELECT} WHERE id = ?1");
    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(id.to_owned())
        .fetch_optional(db)
        .await?
        .ok_or(Error::NotFound)
}

/// `~/` is expanded; the folder must be absolute and not the CLI's default one.
fn folder(input: &str, home: Option<&Path>, default_dir: &Path) -> Result<PathBuf> {
    let input = input.trim();
    let path = match (input.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(input),
    };
    let path: PathBuf = path.components().collect();
    if !path.is_absolute() {
        return Err(Error::Invalid("folder must be an absolute path".into()));
    }
    if path == default_dir || Some(path.as_path()) == home {
        return Err(Error::Invalid(
            "choose a folder of its own for this account".into(),
        ));
    }
    Ok(path)
}

pub async fn add(
    db: &SqlitePool,
    agent: &str,
    name: &str,
    config_dir: &str,
    default_dir: &Path,
) -> Result<Account> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("name is required".into()));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let path = folder(config_dir, home.as_deref(), default_dir)?;
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&path)?;
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO accounts (id, agent, name, config_dir) VALUES (?1, ?2, ?3, ?4)")
        .bind(id.clone())
        .bind(agent.to_owned())
        .bind(name.to_owned())
        .bind(path.to_string_lossy().into_owned())
        .execute(db)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(d) if d.is_unique_violation() => {
                Error::Invalid("an account with this name or folder already exists".into())
            }
            _ => Error::Database(e),
        })?;
    get(db, &id).await
}

/// Forgets the account. Its folder, with the CLI's sign-in and history, is left alone.
pub async fn remove(db: &SqlitePool, id: &str) -> Result<()> {
    let used: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions WHERE account_id = ?1")
        .bind(id.to_owned())
        .fetch_one(db)
        .await?;
    if used > 0 {
        return Err(Error::Invalid(format!(
            "{used} session(s) use this account; delete them first"
        )));
    }
    for sql in [
        "UPDATE projects SET account_id = NULL WHERE account_id = ?1",
        "DELETE FROM accounts WHERE id = ?1",
    ] {
        sqlx::query(sql).bind(id.to_owned()).execute(db).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_expanded_and_the_default_refused() {
        let home = Path::new("/h");
        let default = Path::new("/h/.claude");
        let ok = folder("~/.claude-work/", Some(home), default).unwrap();
        assert_eq!(ok, Path::new("/h/.claude-work"));
        for bad in ["relative", "~/.claude", "/h", "/h/.claude/", ""] {
            assert!(folder(bad, Some(home), default).is_err(), "{bad}");
        }
    }
}
