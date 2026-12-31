use std::path::Path;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::{
    db::now_ms,
    error::{Error, Result},
};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    pub path: String,
    pub preferred_agent: Option<String>,
    pub preferred_model: Option<String>,
    pub account_id: Option<String>,
    pub instructions: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInput {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub path: String,
    pub preferred_agent: Option<String>,
    pub preferred_model: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
    #[serde(default)]
    pub instructions: String,
}

impl ProjectInput {
    /// Trims fields and resolves the folder, so one workspace cannot be added twice.
    fn validated(mut self) -> Result<Self> {
        self.name = self.name.trim().to_owned();
        if self.name.is_empty() {
            return Err(Error::Invalid("name is required".into()));
        }
        let path = Path::new(self.path.trim());
        if !path.is_absolute() {
            return Err(Error::Invalid("folder must be an absolute path".into()));
        }
        let resolved = path
            .canonicalize()
            .ok()
            .filter(|p| p.is_dir())
            .ok_or_else(|| Error::Invalid("folder does not exist".into()))?;
        self.path = resolved
            .to_str()
            .ok_or_else(|| Error::Invalid("folder path is not valid UTF-8".into()))?
            .to_owned();
        let blank_to_none = |v: Option<String>| v.filter(|s| !s.trim().is_empty());
        self.preferred_agent = blank_to_none(self.preferred_agent);
        self.preferred_model = blank_to_none(self.preferred_model);
        self.account_id = blank_to_none(self.account_id);
        Ok(self)
    }
}

fn map_unique(err: sqlx::Error) -> Error {
    match &err {
        sqlx::Error::Database(db) if db.is_unique_violation() => Error::DuplicatePath,
        _ => Error::Database(err),
    }
}

pub async fn list(db: &SqlitePool) -> Result<Vec<Project>> {
    Ok(
        sqlx::query_as("SELECT * FROM projects ORDER BY name COLLATE NOCASE, created_at")
            .fetch_all(db)
            .await?,
    )
}

pub async fn create(db: &SqlitePool, input: ProjectInput) -> Result<Project> {
    let input = input.validated()?;
    let now = now_ms();
    sqlx::query_as(
        "INSERT INTO projects (id, name, description, path, preferred_agent, preferred_model,
             instructions, created_at, updated_at, account_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9) RETURNING *",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(input.name)
    .bind(input.description)
    .bind(input.path)
    .bind(input.preferred_agent)
    .bind(input.preferred_model)
    .bind(input.instructions)
    .bind(now)
    .bind(input.account_id)
    .fetch_one(db)
    .await
    .map_err(map_unique)
}

pub async fn update(db: &SqlitePool, id: &str, input: ProjectInput) -> Result<Project> {
    let input = input.validated()?;
    sqlx::query_as(
        "UPDATE projects SET name = ?2, description = ?3, path = ?4, preferred_agent = ?5,
             preferred_model = ?6, instructions = ?7, updated_at = ?8, account_id = ?9
         WHERE id = ?1 RETURNING *",
    )
    .bind(id)
    .bind(input.name)
    .bind(input.description)
    .bind(input.path)
    .bind(input.preferred_agent)
    .bind(input.preferred_model)
    .bind(input.instructions)
    .bind(now_ms())
    .bind(input.account_id)
    .fetch_optional(db)
    .await
    .map_err(map_unique)?
    .ok_or(Error::NotFound)
}

/// The project for a folder, created (named after it) if there is none.
pub async fn for_folder(db: &SqlitePool, folder: &str) -> Result<Project> {
    let input = ProjectInput {
        name: Path::new(folder)
            .file_name()
            .map_or_else(|| folder.to_owned(), |n| n.to_string_lossy().into_owned()),
        description: String::new(),
        path: folder.to_owned(),
        preferred_agent: None,
        preferred_model: None,
        account_id: None,
        instructions: String::new(),
    }
    .validated()?;
    let existing = list(db).await?.into_iter().find(|p| p.path == input.path);
    match existing {
        Some(project) => Ok(project),
        None => create(db, input).await,
    }
}

/// Removes the project and its session records. Never touches the folder on disk.
pub async fn delete(db: &SqlitePool, id: &str) -> Result<()> {
    let result = sqlx::query("DELETE FROM projects WHERE id = ?1")
        .bind(id)
        .execute(db)
        .await?;
    if result.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn input(name: &str, path: &Path) -> ProjectInput {
        ProjectInput {
            name: name.into(),
            description: String::new(),
            path: path.to_str().unwrap().into(),
            preferred_agent: Some("  ".into()),
            preferred_model: None,
            account_id: None,
            instructions: String::new(),
        }
    }

    #[tokio::test]
    async fn crud_persists_across_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("antro.db");

        let pool = db::open(&file).await.unwrap();
        let made = create(&pool, input(" Demo ", dir.path())).await.unwrap();
        assert_eq!(made.name, "Demo");
        assert_eq!(made.preferred_agent, None);
        pool.close().await;

        let pool = db::open(&file).await.unwrap();
        assert_eq!(list(&pool).await.unwrap().len(), 1);
        let renamed = update(&pool, &made.id, input("Other", dir.path()))
            .await
            .unwrap();
        assert_eq!(renamed.name, "Other");
        delete(&pool, &made.id).await.unwrap();
        assert!(list(&pool).await.unwrap().is_empty());
        assert!(matches!(
            delete(&pool, &made.id).await,
            Err(Error::NotFound)
        ));
        assert!(dir.path().is_dir());
    }

    #[tokio::test]
    async fn rejects_bad_and_duplicate_input() {
        let dir = tempfile::tempdir().unwrap();
        let pool = db::open(&dir.path().join("antro.db")).await.unwrap();

        let blank = create(&pool, input("  ", dir.path())).await;
        assert!(matches!(blank, Err(Error::Invalid(_))));
        let missing = create(&pool, input("x", &dir.path().join("nope"))).await;
        assert!(matches!(missing, Err(Error::Invalid(_))));

        create(&pool, input("a", dir.path())).await.unwrap();
        let again = create(&pool, input("b", &dir.path().join("."))).await;
        assert!(matches!(again, Err(Error::DuplicatePath)));
    }
}
