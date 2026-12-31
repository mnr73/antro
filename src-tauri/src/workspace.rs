//! What a session did to the disk: its repositories, their changes, history and files.
//! Nothing here writes, except the git actions the user asks for by name (ADR 0008).

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
    process::Command,
    time::{Duration, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    error::{Error, Result},
    supervisor,
};

const MAX_CHANGES: usize = 500;
const MAX_TEXT: usize = 400_000;
const MAX_COMMITS: usize = 2000;
const MAX_MATCHES: usize = 200;
/// Entries a file search looks at before giving up.
const MAX_SEARCHED: usize = 200_000;
/// Hooks and the network can be slow; a prompt nobody can answer must not hang for ever.
const GIT_TIMEOUT: Duration = Duration::from_secs(120);
/// Dependency, build and cache folders: never scanned on our own. They can still be opened by
/// hand in the file panel, which reads one folder at a time.
pub(crate) const SKIPPED: [&str; 26] = [
    ".git",
    "node_modules",
    "bower_components",
    ".pnpm-store",
    ".yarn",
    "vendor",
    "target",
    "dist",
    "build",
    ".next",
    ".nuxt",
    ".output",
    ".venv",
    "venv",
    "__pycache__",
    ".tox",
    ".mypy_cache",
    ".pytest_cache",
    ".gradle",
    ".dart_tool",
    "Pods",
    "deps",
    "_build",
    ".cargo",
    ".cache",
    "coverage",
];

/// What the session's transcript says about where it worked.
pub struct Trace {
    pub cwd: PathBuf,
    /// Milliseconds since the epoch.
    pub started: i64,
    /// Name and input of every tool call.
    pub tools: Vec<(String, Value)>,
    /// Folders attached to the session.
    pub linked: Vec<PathBuf>,
    /// The session's own checkouts, attached or not.
    pub worktrees: Vec<PathBuf>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Repo {
    pub root: PathBuf,
    pub name: String,
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u64,
    pub behind: u64,
    pub staged: Vec<Change>,
    pub unstaged: Vec<Change>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub path: String,
    /// The previous name of a renamed file.
    pub old_path: Option<String>,
    /// `M`, `A`, `D`, `R` or `U` (conflict).
    pub status: char,
    pub added: Option<u64>,
    pub removed: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    /// Milliseconds since the epoch.
    pub time: i64,
    pub refs: String,
    pub subject: String,
    pub in_session: bool,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
}

#[derive(Debug, Serialize)]
pub struct Match {
    pub root: PathBuf,
    /// Relative to `root`, `/` separated.
    pub path: String,
}

#[derive(Debug, Serialize)]
pub struct Text {
    pub content: String,
    pub binary: bool,
    pub truncated: bool,
}

fn command(dir: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(dir)
        // Looking must not rewrite the index or run programs a repository configures.
        .args(["--no-optional-locks", "--literal-pathspecs"])
        .args(["-c", "core.fsmonitor=false", "-c", "core.quotePath=false"]);
    command
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = command(dir).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The repository holding `path`, whether or not `path` itself still exists.
fn repo_of(path: &Path) -> Option<PathBuf> {
    let dir = path.ancestors().find(|p| p.is_dir())?;
    let root = git(dir, &["rev-parse", "--show-toplevel"])?;
    Some(PathBuf::from(root.trim_end_matches('\n')))
}

fn nested_repos(dir: &Path, depth: u8, found: &mut BTreeSet<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !entry.file_type().is_ok_and(|t| t.is_dir()) || SKIPPED.iter().any(|s| name == *s) {
            continue;
        }
        let path = entry.path();
        if path.join(".git").exists() {
            found.extend(repo_of(&path));
        } else if depth > 1 {
            nested_repos(&path, depth - 1, found);
        }
    }
}

/// Paths a tool call names: its file arguments, and absolute paths inside a shell command.
pub(crate) fn paths(input: &Value, cwd: &Path) -> Vec<PathBuf> {
    const KEYS: [&str; 5] = ["file_path", "filePath", "notebook_path", "path", "workdir"];
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut found: Vec<PathBuf> = KEYS
        .iter()
        .filter_map(|k| input[*k].as_str())
        .map(|p| cwd.join(p))
        .collect();
    if let Some(command) = input["command"].as_str() {
        let breaks = |c: char| c.is_whitespace() || "\"'`;|&()<>=".contains(c);
        for word in command.split(breaks) {
            match (word.strip_prefix("~/"), &home) {
                (Some(rest), Some(home)) => found.push(home.join(rest)),
                _ if word.starts_with('/') && word.len() > 1 => found.push(word.into()),
                _ => {}
            }
        }
    }
    found
}

pub(crate) fn writes(tool: &str) -> bool {
    let tool = tool.to_ascii_lowercase();
    ["edit", "write", "patch"].iter().any(|w| tool.contains(w)) && !tool.contains("todo")
}

/// Every repository the session could have worked in.
fn candidates(trace: &Trace) -> BTreeSet<PathBuf> {
    let mut found = BTreeSet::new();
    found.extend(repo_of(&trace.cwd));
    nested_repos(&trace.cwd, 2, &mut found);
    found.extend(
        trace
            .linked
            .iter()
            .chain(&trace.worktrees)
            .filter_map(|d| repo_of(d)),
    );
    let dirs: BTreeSet<PathBuf> = trace
        .tools
        .iter()
        .flat_map(|(_, input)| paths(input, &trace.cwd))
        .filter_map(|p| p.ancestors().find(|a| a.is_dir()).map(Path::to_owned))
        .collect();
    found.extend(dirs.iter().filter_map(|d| repo_of(d)));
    // A repository of the whole home folder is dotfiles, not the work of a session.
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        if home != trace.cwd {
            found.remove(&home);
        }
    }
    found
}

fn modified_since(path: &Path, since: i64) -> bool {
    // A deleted file leaves its mark on the folder it was in.
    path.symlink_metadata()
        .or_else(|_| path.parent().unwrap_or(path).symlink_metadata())
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .is_some_and(|t| t.as_millis() as i64 >= since)
}

/// Lines of an untracked file; `None` for links, binaries and anything large.
fn line_count(path: &Path) -> Option<u64> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_TEXT as u64 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    (!bytes.contains(&0)).then(|| String::from_utf8_lossy(&bytes).lines().count() as u64)
}

fn numstat(root: &Path, cached: bool) -> BTreeMap<String, (Option<u64>, Option<u64>)> {
    let mut args = vec!["diff", "--numstat", "-z", "--no-renames", "--no-ext-diff"];
    args.push("--no-textconv");
    if cached {
        args.push("--cached");
    }
    git(root, &args)
        .unwrap_or_default()
        .split('\0')
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let (added, removed) = (parts.next()?, parts.next()?);
            let counts = (added.parse().ok(), removed.parse().ok());
            Some((parts.next()?.to_owned(), counts))
        })
        .collect()
}

fn letter(code: char) -> char {
    match code {
        'A' | 'C' | '?' => 'A',
        'D' => 'D',
        'R' => 'R',
        _ => 'M',
    }
}

/// What is staged, and what is not.
fn changes(root: &Path) -> (Vec<Change>, Vec<Change>) {
    let status = git(
        root,
        &["status", "--porcelain", "-z", "--untracked-files=all"],
    )
    .unwrap_or_default();
    let (index, tree) = (numstat(root, true), numstat(root, false));
    let change = |path: &str, old: Option<&str>, status, counts: Option<&(_, _)>| {
        let (added, removed) = counts
            .copied()
            .unwrap_or_else(|| (line_count(&root.join(path)), Some(0)));
        Change {
            path: path.to_owned(),
            old_path: old.map(str::to_owned),
            status,
            added,
            removed,
        }
    };

    let mut entries = status.split('\0');
    let (mut staged, mut unstaged) = (Vec::new(), Vec::new());
    while let Some(entry) = entries.next() {
        let (Some(code), Some(path)) = (entry.get(..2), entry.get(3..)) else {
            continue;
        };
        // A rename or copy is followed by the old name.
        let old = code.contains(['R', 'C']).then(|| entries.next()).flatten();
        let mut codes = code.chars();
        let (x, y) = (codes.next().unwrap_or(' '), codes.next().unwrap_or(' '));
        if code.contains('U') || code == "DD" || code == "AA" {
            unstaged.push(change(path, None, 'U', tree.get(path)));
        } else {
            if !matches!(x, ' ' | '?') {
                staged.push(change(path, old, letter(x), index.get(path)));
            }
            if y != ' ' {
                unstaged.push(change(path, None, letter(y), tree.get(path)));
            }
        }
        if staged.len() + unstaged.len() >= MAX_CHANGES {
            break;
        }
    }
    (staged, unstaged)
}

fn one_line(root: &Path, args: &[&str]) -> Option<String> {
    git(root, args)
        .map(|out| out.trim().to_owned())
        .filter(|out| !out.is_empty())
}

/// Commits the branch has that its upstream lacks, and the other way round.
fn ahead_behind(root: &Path) -> (u64, u64) {
    let counts = one_line(
        root,
        &["rev-list", "--left-right", "--count", "@{upstream}...HEAD"],
    )
    .unwrap_or_default();
    let mut counts = counts.split_whitespace().map(|n| n.parse().unwrap_or(0));
    let behind = counts.next().unwrap_or(0);
    (counts.next().unwrap_or(0), behind)
}

/// The repositories this session changed, each with everything uncommitted in it, including
/// changes the session did not make.
pub fn repos(trace: &Trace) -> Vec<Repo> {
    // One git call per folder, not per edit.
    let folders: BTreeSet<PathBuf> = trace
        .tools
        .iter()
        .filter(|(name, _)| writes(name))
        .flat_map(|(_, input)| paths(input, &trace.cwd))
        .filter_map(|p| p.ancestors().find(|a| a.is_dir()).map(Path::to_owned))
        .collect();
    let written: BTreeSet<PathBuf> = folders.iter().filter_map(|d| repo_of(d)).collect();
    candidates(trace)
        .into_iter()
        .filter_map(|root| {
            let (staged, unstaged) = changes(&root);
            let since = format!("--since=@{}", trace.started / 1000);
            // Outside the working folder a session often only reads, so only an edit counts.
            let within = root.starts_with(&trace.cwd)
                || trace.cwd.starts_with(&root)
                || trace.linked.iter().any(|d| d.starts_with(&root));
            // A worktree is the session's own, so it is always worth showing.
            let touched = trace.worktrees.contains(&root)
                || written.contains(&root)
                // Changes made through the shell leave no tool call naming the file.
                || (within
                    && (staged
                        .iter()
                        .chain(&unstaged)
                        .any(|f| modified_since(&root.join(&f.path), trace.started))
                        || one_line(&root, &["log", "-1", "--format=%h", &since]).is_some()));
            touched.then(|| {
                let (ahead, behind) = ahead_behind(&root);
                Repo {
                    name: folder_name(&root),
                    branch: one_line(&root, &["symbolic-ref", "--short", "-q", "HEAD"]),
                    upstream: one_line(&root, &["rev-parse", "--abbrev-ref", "@{upstream}"]),
                    ahead,
                    behind,
                    staged,
                    unstaged,
                    root,
                }
            })
        })
        .collect()
}

fn folder_name(root: &Path) -> String {
    root.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

fn known(trace: &Trace, root: &Path) -> Result<()> {
    if candidates(trace).contains(root) {
        Ok(())
    } else {
        Err(Error::Invalid("not a repository of this session".into()))
    }
}

fn inside(path: &str) -> Result<&str> {
    if Path::new(path)
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
        Ok(path)
    } else {
        Err(Error::Invalid("path leaves the folder".into()))
    }
}

fn clip(mut text: String) -> (String, bool) {
    if text.len() <= MAX_TEXT {
        return (text, false);
    }
    let end = (0..=MAX_TEXT).rev().find(|&i| text.is_char_boundary(i));
    text.truncate(end.unwrap_or(0));
    (text, true)
}

fn text(content: String) -> Text {
    let (content, truncated) = clip(content);
    Text {
        content,
        binary: false,
        truncated,
    }
}

/// Unified diff of one file: what is staged, or what is not yet.
pub fn diff(trace: &Trace, root: &Path, path: &str, staged: bool) -> Result<Text> {
    known(trace, root)?;
    let path = inside(path)?;
    let tracked = git(root, &["ls-files", "--error-unmatch", "--", path]).is_some();
    let mut diff = command(root);
    diff.args(["diff", "--no-ext-diff", "--no-textconv", "--no-color"]);
    if staged {
        diff.args(["--cached", "--", path]);
    } else if tracked {
        diff.args(["--", path]);
    } else {
        diff.args(["--no-index", "--", "/dev/null", path]);
    }
    // `--no-index` exits 1 when the files differ, so the status says nothing.
    Ok(text(
        String::from_utf8_lossy(&diff.output()?.stdout).into_owned(),
    ))
}

/// The newest `limit` commits of every branch, children before parents, for the graph.
pub fn commits(trace: &Trace, root: &Path, limit: usize) -> Result<Vec<Commit>> {
    known(trace, root)?;
    let limit = limit.min(MAX_COMMITS).to_string();
    let format = "--format=%H%x1f%P%x1f%an%x1f%ct%x1f%D%x1f%s";
    let log = git(
        root,
        &[
            "log",
            "--exclude=refs/stash",
            "--all",
            "--topo-order",
            "-n",
            &limit,
            "-z",
            format,
        ],
    )
    .unwrap_or_default();
    Ok(log
        .split('\0')
        .filter_map(|record| {
            let mut f = record.splitn(6, '\x1f');
            let hash = f.next()?.to_owned();
            let parents = f.next()?.split_whitespace().map(str::to_owned).collect();
            let author = f.next()?.to_owned();
            let time = f.next()?.parse::<i64>().ok()? * 1000;
            Some(Commit {
                hash,
                parents,
                author,
                time,
                refs: f.next()?.to_owned(),
                subject: f.next()?.to_owned(),
                in_session: time >= trace.started,
            })
        })
        .collect())
}

pub fn commit_diff(trace: &Trace, root: &Path, hash: &str) -> Result<Text> {
    known(trace, root)?;
    if hash.is_empty() || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Invalid("not a commit id".into()));
    }
    let out = git(
        root,
        &[
            "show",
            "--format=",
            "--diff-merges=first-parent",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            hash,
        ],
    )
    .ok_or(Error::NotFound)?;
    Ok(text(out))
}

/// A git action the user asked for.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Stage { paths: Vec<String> },
    Unstage { paths: Vec<String> },
    Commit { message: String },
    Fetch,
    Pull,
    Push,
}

fn checked(paths: &[String]) -> Result<Vec<&str>> {
    if paths.is_empty() {
        return Err(Error::Invalid("no files given".into()));
    }
    paths.iter().map(|p| inside(p)).collect()
}

fn arguments(root: &Path, action: &Action) -> Result<Vec<String>> {
    let has_head = || git(root, &["rev-parse", "--verify", "-q", "HEAD"]).is_some();
    let (mut args, paths): (Vec<&str>, Vec<&str>) = match action {
        Action::Stage { paths } => (vec!["add", "-A", "--"], checked(paths)?),
        Action::Unstage { paths } if has_head() => (vec!["reset", "-q", "--"], checked(paths)?),
        Action::Unstage { paths } => (vec!["rm", "--cached", "-r", "-q", "--"], checked(paths)?),
        Action::Commit { message } => {
            if message.trim().is_empty() {
                return Err(Error::Invalid("write a commit message".into()));
            }
            (vec!["commit", "-m", message.trim()], Vec::new())
        }
        Action::Fetch => (vec!["fetch", "--prune"], Vec::new()),
        // A merge or rebase can stop on conflicts; that belongs in a terminal or with the agent.
        Action::Pull => (vec!["pull", "--ff-only"], Vec::new()),
        Action::Push => return push_arguments(root),
    };
    args.extend(paths);
    Ok(args.into_iter().map(str::to_owned).collect())
}

/// Never forced. A branch with no upstream is published to `origin`, or to the only remote.
fn push_arguments(root: &Path) -> Result<Vec<String>> {
    if one_line(root, &["rev-parse", "--abbrev-ref", "@{upstream}"]).is_some() {
        return Ok(vec!["push".into()]);
    }
    let branch = one_line(root, &["symbolic-ref", "--short", "-q", "HEAD"])
        .ok_or_else(|| Error::Invalid("check out a branch before pushing".into()))?;
    let remotes = one_line(root, &["remote"]).unwrap_or_default();
    let mut names: Vec<&str> = remotes.lines().collect();
    if names.contains(&"origin") {
        names = vec!["origin"];
    }
    match names[..] {
        [remote] => Ok(["push", "-u", remote, &branch].map(str::to_owned).to_vec()),
        [] => Err(Error::Invalid("this repository has no remote".into())),
        _ => Err(Error::Invalid(
            "several remotes and no upstream; set one in a terminal first".into(),
        )),
    }
}

/// Runs a user's git action with their own configuration, hooks and credential helpers.
/// Returns what git said.
pub async fn run(trace: &Trace, root: &Path, action: &Action) -> Result<String> {
    known(trace, root)?;
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(root)
        .args(["--literal-pathspecs", "-c", "core.quotePath=false"])
        .args(arguments(root, action)?)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    let child = supervisor::spawn(command)?;
    let pid = child.id();
    let Ok(out) = tokio::time::timeout(GIT_TIMEOUT, child.wait_with_output()).await else {
        supervisor::reap_group(pid);
        return Err(Error::Invalid(
            "git did not finish in time; it may be waiting for a password".into(),
        ));
    };
    let out = out?;
    let said = [out.stdout, out.stderr]
        .iter()
        .map(|bytes| String::from_utf8_lossy(bytes).trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if out.status.success() {
        Ok(clip(said).0)
    } else {
        Err(Error::Invalid(clip(said).0))
    }
}

/// The working folder, plus any repository the session changed outside it.
pub fn roots(trace: &Trace) -> Vec<PathBuf> {
    let mut roots = vec![trace.cwd.clone()];
    let attached = trace.linked.iter().chain(&trace.worktrees).cloned();
    for dir in attached.chain(repos(trace).into_iter().map(|r| r.root)) {
        if !roots
            .iter()
            .any(|r| dir.starts_with(r) || trace.cwd.starts_with(&dir))
        {
            roots.push(dir);
        }
    }
    roots
}

/// `relative` under `root`, refusing anything (links included) that leads out of it.
fn under(trace: &Trace, root: &Path, relative: &str) -> Result<PathBuf> {
    if root != trace.cwd && !trace.linked.iter().any(|d| d == root) {
        known(trace, root)?;
    }
    let full = root.join(inside(relative)?).canonicalize()?;
    if full.starts_with(root.canonicalize()?) {
        Ok(full)
    } else {
        Err(Error::Invalid("path leaves the folder".into()))
    }
}

/// One folder's content, folders first. Asked as folders are opened, so size does not matter.
pub fn list_dir(trace: &Trace, root: &Path, path: &str) -> Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = fs::read_dir(under(trace, root, path)?)?
        .flatten()
        .filter(|e| e.file_name() != ".git")
        .map(|e| Entry {
            name: e.file_name().to_string_lossy().into_owned(),
            dir: e.file_type().is_ok_and(|t| t.is_dir()),
        })
        .collect();
    entries.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
    Ok(entries)
}

/// Files whose path contains `query`, shallow ones first. Dependency and build folders are
/// left out.
pub fn search(trace: &Trace, query: &str) -> Vec<Match> {
    let needle = query.trim().to_lowercase();
    let mut found = Vec::new();
    let mut seen = 0;
    for root in roots(trace) {
        let mut queue = VecDeque::from([root.clone()]);
        while let Some(dir) = queue.pop_front() {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                seen += 1;
                if needle.is_empty() || found.len() >= MAX_MATCHES || seen > MAX_SEARCHED {
                    return found;
                }
                let path = entry.path();
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    let name = entry.file_name();
                    if !SKIPPED.iter().any(|s| name == *s) {
                        queue.push_back(path);
                    }
                } else if let Ok(relative) = path.strip_prefix(&root) {
                    let relative = relative.to_string_lossy();
                    if relative.to_lowercase().contains(&needle) {
                        found.push(Match {
                            root: root.clone(),
                            path: relative.into_owned(),
                        });
                    }
                }
            }
        }
    }
    found
}

#[derive(Debug, Serialize)]
pub struct Browse {
    pub path: PathBuf,
    pub parent: Option<PathBuf>,
    pub dirs: Vec<String>,
}

/// The folders under `path`, or under the home folder. For choosing a folder on a machine
/// whose own file picker cannot be shown.
pub fn browse(path: Option<&str>) -> Result<Browse> {
    let path = match path.map(str::trim).filter(|p| !p.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => std::env::var_os("HOME").map_or_else(|| "/".into(), PathBuf::from),
    };
    if !path.is_absolute() {
        return Err(Error::Invalid("folder must be an absolute path".into()));
    }
    let path = path.canonicalize()?;
    let mut dirs: Vec<String> = fs::read_dir(&path)?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    dirs.sort_by_cached_key(|n| (n.starts_with('.'), n.to_lowercase()));
    Ok(Browse {
        parent: path.parent().map(Path::to_owned),
        path,
        dirs,
    })
}

pub fn read_file(trace: &Trace, root: &Path, path: &str) -> Result<Text> {
    let full = under(trace, root, path)?;
    if !full.is_file() {
        return Err(Error::Invalid("not a file".into()));
    }
    let mut bytes = Vec::new();
    fs::File::open(full)?
        .take(MAX_TEXT as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.contains(&0) {
        return Ok(Text {
            content: String::new(),
            binary: true,
            truncated: false,
        });
    }
    Ok(text(String::from_utf8_lossy(&bytes).into_owned()))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn repo(dir: &Path, name: &str) -> PathBuf {
        let root = dir.join(name);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.txt"), "one\n").unwrap();
        for args in [
            &["init", "-q", "-b", "trunk"][..],
            &["add", "."],
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-qm",
                "first",
            ],
        ] {
            assert!(git(&root, args).is_some(), "{args:?}");
        }
        root.canonicalize().unwrap()
    }

    fn trace(cwd: &Path, started: i64, tools: Vec<(String, Value)>) -> Trace {
        Trace {
            cwd: cwd.to_owned(),
            started,
            tools,
            linked: Vec::new(),
            worktrees: Vec::new(),
        }
    }

    #[test]
    fn only_repositories_the_session_changed_with_all_their_changes() {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path().canonicalize().unwrap();
        let (one, two) = (repo(&cwd, "one"), repo(&cwd, "two"));
        fs::write(one.join("a.txt"), "two\n").unwrap();
        fs::write(one.join("new.txt"), "x\ny\n").unwrap();
        fs::write(two.join("a.txt"), "old edit\n").unwrap();

        // Started after every change above, so only the tool call ties a repository to it.
        let later = crate::db::now_ms() + 60_000;
        let edit = json!({ "file_path": one.join("a.txt") });
        let t = trace(&cwd, later, vec![("Edit".into(), edit)]);
        let found = repos(&t);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].root, one);
        assert!(found[0].staged.is_empty());
        let listed: Vec<_> = found[0]
            .unstaged
            .iter()
            .map(|f| (f.path.as_str(), f.status, f.added, f.removed))
            .collect();
        assert_eq!(
            listed,
            [
                ("a.txt", 'M', Some(1), Some(1)),
                ("new.txt", 'A', Some(2), Some(0))
            ]
        );
        let shown = |path, staged| diff(&t, &one, path, staged).unwrap().content;
        assert!(shown("new.txt", false).contains("+y"));
        assert!(shown("a.txt", false).contains("-one"));

        // A file changed since the session began counts even with no tool call.
        assert_eq!(repos(&trace(&cwd, 0, Vec::new())).len(), 2);
        assert!(repos(&trace(&cwd, later, Vec::new())).is_empty());
    }

    #[test]
    fn history_and_files_stay_inside_the_session() {
        let dir = tempfile::tempdir().unwrap();
        let root = repo(dir.path(), "one");
        let other = tempfile::tempdir().unwrap();
        let outside = repo(other.path(), "other");
        let t = trace(&root, 0, Vec::new());

        let log = commits(&t, &root, 10).unwrap();
        assert_eq!(log[0].subject, "first");
        assert!(commit_diff(&t, &root, &log[0].hash)
            .unwrap()
            .content
            .contains("+one"));
        assert!(commit_diff(&t, &root, "--help").is_err());
        assert!(commits(&t, &outside, 10).is_err());

        let names = |path| {
            let entries = list_dir(&t, &root, path).unwrap();
            entries.into_iter().map(|e| e.name).collect::<Vec<_>>()
        };
        fs::create_dir(root.join("src")).unwrap();
        fs::write(root.join("src/deep.rs"), "").unwrap();
        assert_eq!(names(""), ["src", "a.txt"]);
        assert_eq!(names("src"), ["deep.rs"]);
        assert!(list_dir(&t, &root, "..").is_err());
        assert_eq!(search(&t, "DEEP")[0].path, "src/deep.rs");
        assert_eq!(read_file(&t, &root, "a.txt").unwrap().content, "one\n");
        assert!(read_file(&t, &root, "../one/a.txt").is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(outside.join("a.txt"), root.join("link")).unwrap();
            assert!(read_file(&t, &root, "link").is_err());
        }
    }

    #[tokio::test]
    async fn stage_commit_push_and_pull_without_forcing() {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path().canonicalize().unwrap();
        let root = repo(&cwd, "one");
        let remote = cwd.join("remote.git");
        assert!(git(&cwd, &["init", "-q", "--bare", "remote.git"]).is_some());
        for args in [
            &["remote", "add", "origin", remote.to_str().unwrap()][..],
            &["config", "user.name", "t"],
            &["config", "user.email", "t@t"],
        ] {
            assert!(git(&root, args).is_some(), "{args:?}");
        }
        let t = trace(&cwd, 1_000_000_000_000, Vec::new());
        let act = async |action| run(&t, &root, &action).await;
        fs::write(root.join("a.txt"), "two\n").unwrap();
        let paths = vec!["a.txt".to_owned()];

        act(Action::Stage {
            paths: paths.clone(),
        })
        .await
        .unwrap();
        assert_eq!(repos(&t)[0].staged.len(), 1);
        assert!(diff(&t, &root, "a.txt", true)
            .unwrap()
            .content
            .contains("+two"));
        act(Action::Unstage {
            paths: paths.clone(),
        })
        .await
        .unwrap();
        assert!(repos(&t)[0].staged.is_empty());

        let empty = Action::Commit {
            message: "  ".into(),
        };
        assert!(act(empty).await.is_err());
        act(Action::Stage { paths }).await.unwrap();
        act(Action::Commit {
            message: "second".into(),
        })
        .await
        .unwrap();
        act(Action::Push).await.unwrap();
        let state = &repos(&t)[0];
        assert_eq!(state.upstream.as_deref(), Some("origin/trunk"));
        assert_eq!((state.ahead, state.behind), (0, 0));
        act(Action::Fetch).await.unwrap();
        act(Action::Pull).await.unwrap();

        // Rewritten history is refused, not forced over the remote.
        assert!(git(&root, &["commit", "-q", "--amend", "-m", "rewritten"]).is_some());
        assert!(act(Action::Push).await.is_err());
        let outside = Action::Stage {
            paths: vec!["../x".into()],
        };
        assert!(act(outside).await.is_err());
    }
}
