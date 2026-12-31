//! Git worktrees: a session's own checkout of a repository, on its own branch, so that two
//! sessions never edit the same files. Removing one never discards work.

use std::{
    fs,
    path::{Component, Path, PathBuf},
    process::Command,
    time::Duration,
};

use serde::Deserialize;

use crate::{
    error::{Error, Result},
    supervisor,
};

/// A dependency install can take minutes.
const SETUP_TIMEOUT: Duration = Duration::from_secs(600);

/// What a fresh checkout lacks, since git does not carry ignored files.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Setup {
    /// Files at the top of the repository to copy, space separated; a trailing `*` matches.
    #[serde(default)]
    pub copy: String,
    /// Shell command run in the new worktree, typed by the user.
    #[serde(default)]
    pub run: String,
}

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(Error::Invalid(
            String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        ))
    }
}

/// The root of the repository holding `dir`.
pub fn repo_root(dir: &Path) -> Result<PathBuf> {
    git(dir, &["rev-parse", "--show-toplevel"])
        .map(|out| PathBuf::from(out.trim_end_matches('\n')))
        .map_err(|_| Error::Invalid(format!("{} is not a git repository", dir.display())))
}

/// Checks out the current commit of `repo` at `dest`, on a new branch.
pub fn create(repo: &Path, dest: &Path, branch: &str) -> Result<()> {
    git(repo, &["rev-parse", "--verify", "-q", "HEAD"]).map_err(|_| {
        Error::Invalid("a worktree needs a repository with at least one commit".into())
    })?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let dest = dest.to_string_lossy();
    git(
        repo,
        &["worktree", "add", "-q", "-b", branch, &dest, "HEAD"],
    )?;
    Ok(())
}

fn matching(repo: &Path, pattern: &str) -> Vec<PathBuf> {
    let relative = Path::new(pattern);
    if !relative
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
        return Vec::new();
    }
    let Some(prefix) = pattern.strip_suffix('*') else {
        return vec![relative.to_owned()];
    };
    let Ok(entries) = fs::read_dir(repo) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(prefix))
        .map(|e| PathBuf::from(e.file_name()))
        .collect()
}

/// Copies and runs what `setup` asks for. A failure is returned as a warning: the worktree is
/// usable, and the agent can finish the job.
pub async fn prepare(repo: &Path, dest: &Path, setup: &Setup) -> Option<String> {
    for file in setup
        .copy
        .split_whitespace()
        .flat_map(|p| matching(repo, p))
    {
        let (from, to) = (repo.join(&file), dest.join(&file));
        if from.is_file() && !to.exists() {
            if let Some(parent) = to.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Err(err) = fs::copy(&from, &to) {
                return Some(format!("could not copy {}: {err}", file.display()));
            }
        }
    }
    let script = setup.run.trim();
    if script.is_empty() {
        return None;
    }
    let mut command = Command::new("sh");
    command.args(["-c", script]).current_dir(dest);
    let child = match supervisor::spawn(command) {
        Ok(child) => child,
        Err(err) => return Some(format!("could not run the setup command: {err}")),
    };
    let pid = child.id();
    let Ok(out) = tokio::time::timeout(SETUP_TIMEOUT, child.wait_with_output()).await else {
        supervisor::reap_group(pid);
        return Some("the setup command did not finish in ten minutes and was stopped".into());
    };
    match out {
        Ok(out) if out.status.success() => None,
        Ok(out) => {
            let said = String::from_utf8_lossy(&out.stderr);
            let tail: Vec<_> = said.trim().lines().rev().take(5).collect();
            let tail: Vec<_> = tail.into_iter().rev().collect();
            Some(format!("the setup command failed:\n{}", tail.join("\n")))
        }
        Err(err) => Some(format!("the setup command failed: {err}")),
    }
}

/// Uncommitted work in a worktree. Untracked files identical to the original's are copies, and
/// do not count.
fn unsaved(repo: &Path, dest: &Path) -> Result<(Vec<String>, Vec<PathBuf>)> {
    let status = git(
        dest,
        &["status", "--porcelain", "-z", "--untracked-files=all"],
    )?;
    let (mut work, mut copies) = (Vec::new(), Vec::new());
    for entry in status.split('\0') {
        let (Some(code), Some(path)) = (entry.get(..2), entry.get(3..)) else {
            continue;
        };
        let same = code == "??"
            && fs::read(dest.join(path))
                .ok()
                .is_some_and(|mine| fs::read(repo.join(path)).is_ok_and(|theirs| theirs == mine));
        if same {
            copies.push(dest.join(path));
        } else {
            work.push(path.to_owned());
        }
    }
    Ok((work, copies))
}

/// Fails if removing `dest` would lose anything.
pub fn check_removable(repo: &Path, dest: &Path) -> Result<()> {
    if !dest.is_dir() {
        return Ok(());
    }
    let (work, _) = unsaved(repo, dest)?;
    if work.is_empty() {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "{} has uncommitted changes ({}); commit or remove them first",
        dest.display(),
        work.iter().take(3).cloned().collect::<Vec<_>>().join(", "),
    )))
}

/// Removes a clean worktree. Its branch stays unless git finds it already merged.
pub fn remove(repo: &Path, dest: &Path, branch: &str) -> Result<()> {
    if dest.is_dir() {
        check_removable(repo, dest)?;
        for copy in unsaved(repo, dest)?.1 {
            fs::remove_file(copy)?;
        }
        let path = dest.to_string_lossy();
        git(repo, &["worktree", "remove", &path])?;
    } else {
        git(repo, &["worktree", "prune"])?;
    }
    let _ = git(repo, &["branch", "-d", branch]);
    Ok(())
}

/// Undoes a worktree made moments ago, when the session around it could not be created.
pub fn discard_new(repo: &Path, dest: &Path, branch: &str) {
    let path = dest.to_string_lossy();
    let _ = git(repo, &["worktree", "remove", "--force", &path]);
    let _ = git(repo, &["branch", "-D", branch]);
}
