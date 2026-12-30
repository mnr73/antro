use sqlx::SqlitePool;

use crate::error::Result;

pub async fn get(db: &SqlitePool, key: &str) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT value FROM application_settings WHERE key = ?1")
            .bind(key)
            .fetch_optional(db)
            .await?,
    )
}

pub async fn set(db: &SqlitePool, key: &str, value: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO application_settings (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
    )
    .bind(key.to_owned())
    .bind(value.to_owned())
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn set_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let pool = crate::db::open(&dir.path().join("antro.db")).await.unwrap();
        assert_eq!(get(&pool, "k").await.unwrap(), None);
        set(&pool, "k", "1").await.unwrap();
        set(&pool, "k", "2").await.unwrap();
        assert_eq!(get(&pool, "k").await.unwrap().as_deref(), Some("2"));
    }
}
