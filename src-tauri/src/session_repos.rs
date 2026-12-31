//! The folders a session works in: its own, and any attached to it, each optionally checked
//! out as a worktree.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::{
    error::{Error, Result},
    worktrees::{self, Setup},
};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SessionRepo {
    /// As the user chose it: the original, never the worktree.
    pub repo_path: String,
    /// `project` for the session's own folder, `linked` for an attached one.
    pub role: String,
    pub branch: Option<String>,
    pub worktree_path: Option<String>,
}

impl SessionRepo {
    /// Where the agent actually works.
    pub fn dir(&self) -> PathBuf {
        self.worktree_path
            .as_ref()
            .unwrap_or(&self.repo_path)
            .into()
    }
}

/// A folder to attach.
#[derive(Debug, Clone, Deserialize)]
pub struct Linked {
    pub path: String,
    /// Present to check it out as a worktree.
    pub worktree: Option<Setup>,
}

pub async fn list(db: &SqlitePool, session_id: &str) -> Result<Vec<SessionRepo>> {
    Ok(sqlx::query_as(
        "SELECT repo_path, role, branch, worktree_path FROM session_repositories
         WHERE session_id = ?1 ORDER BY role DESC, repo_path",
    )
    .bind(session_id.to_owned())
    .fetch_all(db)
    .await?)
}

/// The attached folders, as the agent should be given them.
pub async fn extra_dirs(db: &SqlitePool, session_id: &str) -> Result<Vec<PathBuf>> {
    Ok(list(db, session_id)
        .await?
        .iter()
        .filter(|r| r.role == "linked")
        .map(SessionRepo::dir)
        .collect())
}

/// Where the next worktree of `repo` goes: `<base>/<session>/<repository name>`.
fn destination(base: &Path, session_id: &str, repo: &Path) -> PathBuf {
    let short: String = session_id.chars().take(8).collect();
    let name = repo
        .file_name()
        .map_or_else(|| "repo".into(), |n| n.to_string_lossy().into_owned());
    let folder = base.join(short);
    let mut dest = folder.join(&name);
    let mut n = 2;
    while dest.exists() {
        dest = folder.join(format!("{name}-{n}"));
        n += 1;
    }
    dest
}

fn branch(session_id: &str) -> String {
    let short: String = session_id.chars().take(8).collect();
    format!("antro/{short}")
}

/// Moves the session's own folder into a worktree. Returns a setup warning, if any.
pub async fn isolate(
    db: &SqlitePool,
    base: &Path,
    session_id: &str,
    cwd: &str,
    setup: &Setup,
) -> Result<Option<String>> {
    let cwd = Path::new(cwd).canonicalize()?;
    let repo = worktrees::repo_root(&cwd)?;
    let inside = cwd.strip_prefix(&repo).unwrap_or(Path::new("")).to_owned();
    let dest = destination(base, session_id, &repo);
    let branch = branch(session_id);
    worktrees::create(&repo, &dest, &branch)?;
    let warning = worktrees::prepare(&repo, &dest, setup).await;
    for (sql, value) in [
        (
            "UPDATE session_repositories SET repo_path = ?2 WHERE session_id = ?1 AND role = 'project'",
            repo.to_string_lossy().into_owned(),
        ),
        (
            "UPDATE session_repositories SET worktree_path = ?2 WHERE session_id = ?1 AND role = 'project'",
            dest.to_string_lossy().into_owned(),
        ),
        (
            "UPDATE session_repositories SET branch = ?2 WHERE session_id = ?1 AND role = 'project'",
            branch.clone(),
        ),
        (
            "UPDATE sessions SET cwd = ?2 WHERE id = ?1",
            dest.join(inside).to_string_lossy().trim_end_matches('/').to_owned(),
        ),
    ] {
        sqlx::query(sql)
            .bind(session_id.to_owned())
            .bind(value)
            .execute(db)
            .await?;
    }
    Ok(warning)
}

pub async fn attach(
    db: &SqlitePool,
    base: &Path,
    session_id: &str,
    linked: &Linked,
) -> Result<Option<String>> {
    let path = Path::new(linked.path.trim());
    if !path.is_absolute() || !path.is_dir() {
        return Err(Error::Invalid("choose an existing folder".into()));
    }
    let mut path = path.canonicalize()?;
    if linked.worktree.is_some() {
        path = worktrees::repo_root(&path)?;
    }
    let repo_path = path.to_string_lossy().into_owned();
    if list(db, session_id)
        .await?
        .iter()
        .any(|r| r.repo_path == repo_path)
    {
        return Err(Error::Invalid(
            "this session already has that folder".into(),
        ));
    }
    let (mut made, mut warning) = (None, None);
    if let Some(setup) = &linked.worktree {
        let dest = destination(base, session_id, &path);
        let branch = branch(session_id);
        worktrees::create(&path, &dest, &branch)?;
        warning = worktrees::prepare(&path, &dest, setup).await;
        made = Some((dest.to_string_lossy().into_owned(), branch));
    }
    let (worktree, branch) = made.unzip();
    sqlx::query(
        "INSERT INTO session_repositories (session_id, repo_path, role, branch, worktree_path)
         VALUES (?1, ?2, 'linked', ?3, ?4)",
    )
    .bind(session_id.to_owned())
    .bind(repo_path)
    .bind(branch)
    .bind(worktree)
    .execute(db)
    .await?;
    Ok(warning)
}

fn worktree(repo: &SessionRepo) -> Option<(&Path, &Path, &str)> {
    let dest = repo.worktree_path.as_deref()?;
    Some((
        Path::new(&repo.repo_path),
        Path::new(dest),
        repo.branch.as_deref()?,
    ))
}

pub async fn detach(db: &SqlitePool, session_id: &str, repo_path: &str) -> Result<()> {
    let repos = list(db, session_id).await?;
    let found = repos
        .iter()
        .find(|r| r.repo_path == repo_path && r.role == "linked")
        .ok_or(Error::NotFound)?;
    if let Some((repo, dest, branch)) = worktree(found) {
        worktrees::remove(repo, dest, branch)?;
    }
    sqlx::query("DELETE FROM session_repositories WHERE session_id = ?1 AND repo_path = ?2")
        .bind(session_id.to_owned())
        .bind(repo_path.to_owned())
        .execute(db)
        .await?;
    Ok(())
}

/// Removes a session's worktrees, all or none: nothing goes while any holds unsaved work.
pub async fn remove_worktrees(db: &SqlitePool, session_id: &str) -> Result<()> {
    let repos = list(db, session_id).await?;
    for (repo, dest, _) in repos.iter().filter_map(worktree) {
        worktrees::check_removable(repo, dest)?;
    }
    for (repo, dest, branch) in repos.iter().filter_map(worktree) {
        // A repository that has since been deleted has nothing left to tidy.
        if repo.is_dir() {
            worktrees::remove(repo, dest, branch)?;
        }
    }
    Ok(())
}

/// Undoes the worktrees of a session that could not be created.
pub async fn discard_new(db: &SqlitePool, session_id: &str) {
    let repos = list(db, session_id).await.unwrap_or_default();
    for (repo, dest, branch) in repos.iter().filter_map(worktree) {
        worktrees::discard_new(repo, dest, branch);
    }
}
