//! Skills are folders with a `SKILL.md`. Antro lists those in the folders the user registered,
//! and tells from a session's tool calls which ones the agent read or wrote. It only reads.

use std::{
    collections::{BTreeSet, HashSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use serde::Serialize;
use serde_json::Value;

use crate::workspace::{paths, writes, SKIPPED};

const FILE: &str = "SKILL.md";
/// Settings key holding the registered folders, as a JSON array.
pub const FOLDERS: &str = "skill_folders";
const MAX_DEPTH: u8 = 5;
const MAX_SKILLS: usize = 2000;
/// Front matter is at the top; this is plenty.
const HEAD: u64 = 8 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct Skill {
    pub name: String,
    pub description: String,
    /// The `SKILL.md` itself.
    pub path: PathBuf,
    /// The registered folder it was found in.
    pub folder: String,
    pub size: u64,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Touch {
    Read,
    Written,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub call_id: String,
    pub name: String,
    /// Empty when the agent named a skill that is not in a registered folder.
    pub path: PathBuf,
    pub action: Touch,
}

pub struct Call {
    pub id: String,
    pub name: String,
    pub input: Value,
}

fn expand(folder: &str) -> PathBuf {
    match (folder.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => folder.into(),
    }
}

/// `name` and `description` from the front matter, block scalars included.
fn front_matter(text: &str) -> (String, String) {
    let mut lines = text.lines().peekable();
    let (mut name, mut description) = (String::new(), String::new());
    if lines.next() != Some("---") {
        return (name, description);
    }
    while let Some(line) = lines.next() {
        if line == "---" {
            break;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let target = match key {
            "name" => &mut name,
            "description" => &mut description,
            _ => continue,
        };
        let mut value = value.trim().to_owned();
        if value.is_empty() || value.starts_with(['>', '|']) {
            value.clear();
            while let Some(next) = lines.peek().filter(|l| l.starts_with([' ', '\t'])) {
                value = format!("{value} {}", next.trim()).trim().to_owned();
                lines.next();
            }
        }
        *target = value.trim_matches(['"', '\'']).to_owned();
    }
    (name, description)
}

fn read_skill(path: &Path, folder: &str) -> Option<Skill> {
    let path = path.canonicalize().ok()?;
    let size = path.metadata().ok()?.len();
    let mut head = Vec::new();
    fs::File::open(&path)
        .ok()?
        .take(HEAD)
        .read_to_end(&mut head)
        .ok()?;
    let (mut name, description) = front_matter(&String::from_utf8_lossy(&head));
    if name.is_empty() {
        name = folder_name(&path);
    }
    Some(Skill {
        name,
        description,
        path,
        folder: folder.to_owned(),
        size,
    })
}

fn folder_name(skill_file: &Path) -> String {
    skill_file
        .parent()
        .and_then(Path::file_name)
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

fn scan(dir: &Path, folder: &str, depth: u8, seen: &mut HashSet<PathBuf>, found: &mut Vec<Skill>) {
    // Skill folders are often links, so follow them, but never twice.
    let Ok(real) = dir.canonicalize() else {
        return;
    };
    if found.len() >= MAX_SKILLS || !seen.insert(real) {
        return;
    }
    if dir.join(FILE).is_file() {
        found.extend(read_skill(&dir.join(FILE), folder));
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let hidden = name.to_string_lossy().starts_with('.');
        if !hidden && !SKIPPED.iter().any(|s| name == *s) && entry.path().is_dir() {
            scan(&entry.path(), folder, depth - 1, seen, found);
        }
    }
}

pub fn list(folders: &[String]) -> Vec<Skill> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for folder in folders {
        scan(&expand(folder), folder, MAX_DEPTH, &mut seen, &mut found);
    }
    found.sort_by_cached_key(|s| s.name.to_lowercase());
    found
}

/// Which skills each successful tool call read or wrote.
pub fn activity(calls: &[Call], cwd: &Path, catalog: &[Skill]) -> Vec<Activity> {
    let mut found = Vec::new();
    for call in calls {
        let mut add = |name: String, path: PathBuf, action| {
            found.push(Activity {
                call_id: call.id.clone(),
                name,
                path,
                action,
            });
        };
        // An agent's own skill tool names the skill instead of a file.
        if call.name.eq_ignore_ascii_case("skill") {
            let named = call.input["skill"].as_str().or(call.input["name"].as_str());
            if let Some(name) = named {
                let path = catalog.iter().find(|s| s.name == name);
                let path = path.map(|s| s.path.clone()).unwrap_or_default();
                add(name.to_owned(), path, Touch::Read);
            }
            continue;
        }
        let command = call.input["command"].as_str().unwrap_or_default();
        let mentioned: BTreeSet<PathBuf> = paths(&call.input, cwd).into_iter().collect();
        for path in mentioned {
            let real = path.canonicalize().unwrap_or_else(|_| path.clone());
            let skill = catalog
                .iter()
                .find(|s| s.path.parent().is_some_and(|dir| real.starts_with(dir)));
            let is_file = real.file_name().is_some_and(|n| n == FILE);
            let shown = path.to_string_lossy();
            let written = writes(&call.name)
                || command.contains(&format!("> {shown}"))
                || command.contains(&format!(">{shown}"));
            // Listing a skill's folder is not reading it.
            let action = match (written, is_file) {
                (true, _) if is_file || skill.is_some() => Touch::Written,
                (false, true) => Touch::Read,
                _ => continue,
            };
            match skill {
                Some(skill) => add(skill.name.clone(), skill.path.clone(), action),
                None => add(folder_name(&real), real, action),
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn lists_skills_and_tells_reading_from_writing() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let skill = root.join("group/design");
        fs::create_dir_all(&skill).unwrap();
        fs::create_dir_all(root.join(".archive/old")).unwrap();
        fs::write(root.join(".archive/old").join(FILE), "old").unwrap();
        fs::write(
            skill.join(FILE),
            "---\nname: ui-design\ndescription: >\n  Make it\n  clear.\n---\nbody",
        )
        .unwrap();

        let catalog = list(&[root.to_string_lossy().into_owned()]);
        assert_eq!(catalog.len(), 1);
        assert_eq!(catalog[0].name, "ui-design");
        assert_eq!(catalog[0].description, "Make it clear.");

        let call = |id: &str, name: &str, input| Call {
            id: id.into(),
            name: name.into(),
            input,
        };
        let file = skill.join(FILE);
        let calls = [
            call("1", "Read", json!({ "file_path": file })),
            call("2", "Edit", json!({ "file_path": skill.join("notes.md") })),
            call("3", "Skill", json!({ "skill": "elsewhere" })),
            call(
                "4",
                "Bash",
                json!({ "command": format!("ls {}", skill.display()) }),
            ),
            call(
                "5",
                "Bash",
                json!({ "command": format!("echo x > {}", file.display()) }),
            ),
        ];
        let seen: Vec<_> = activity(&calls, &root, &catalog)
            .into_iter()
            .map(|a| (a.call_id, a.name, a.action))
            .collect();
        let expected = [
            ("1", "ui-design", Touch::Read),
            ("2", "ui-design", Touch::Written),
            ("3", "elsewhere", Touch::Read),
            ("5", "ui-design", Touch::Written),
        ]
        .map(|(id, name, action)| (id.to_owned(), name.to_owned(), action));
        assert_eq!(seen, expected);
    }
}
