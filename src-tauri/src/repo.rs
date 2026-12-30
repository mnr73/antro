//! Read-only inspection of a workspace folder.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use serde::Serialize;

/// Agent instruction files we detect and preserve. Antro never writes to them.
const INSTRUCTION_FILES: [&str; 4] = [
    "AGENTS.md",
    "CLAUDE.md",
    "GEMINI.md",
    ".github/copilot-instructions.md",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitInfo {
    pub root: PathBuf,
    /// `None` when HEAD is detached.
    pub branch: Option<String>,
    pub dirty_files: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathInfo {
    pub exists: bool,
    pub git: Option<GitInfo>,
    pub instruction_files: Vec<String>,
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        // Inspecting must not rewrite the index or run a repo-configured fsmonitor program.
        .args(["--no-optional-locks", "-c", "core.fsmonitor=false"])
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
}

pub fn inspect(path: &Path) -> PathInfo {
    if !path.is_dir() {
        return PathInfo {
            exists: false,
            git: None,
            instruction_files: Vec::new(),
        };
    }
    let git_info = git(path, &["rev-parse", "--show-toplevel"]).map(|root| GitInfo {
        root: PathBuf::from(root),
        branch: git(path, &["symbolic-ref", "--short", "-q", "HEAD"]),
        dirty_files: git(path, &["status", "--porcelain"]).map_or(0, |s| s.lines().count()),
    });
    let instruction_files = INSTRUCTION_FILES
        .iter()
        .filter(|f| path.join(f).is_file())
        .map(|f| (*f).to_owned())
        .collect();
    PathInfo {
        exists: true,
        git: git_info,
        instruction_files,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_folder() {
        assert!(!inspect(Path::new("/nonexistent/antro")).exists);
    }

    #[test]
    fn detects_repo_branch_changes_and_instructions() {
        let dir = tempfile::tempdir().unwrap();
        assert!(inspect(dir.path()).git.is_none());

        assert!(git(dir.path(), &["init", "-q", "-b", "trunk"]).is_some());
        std::fs::write(dir.path().join("AGENTS.md"), "hi").unwrap();

        let info = inspect(dir.path());
        let repo = info.git.unwrap();
        assert_eq!(repo.branch.as_deref(), Some("trunk"));
        assert_eq!(repo.dirty_files, 1);
        assert_eq!(info.instruction_files, ["AGENTS.md"]);
    }
}
