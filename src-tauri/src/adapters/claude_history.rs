//! Claude Code keeps every conversation, from the terminal or headless, as JSON lines under
//! its config folder. Reading them lets Antro show and continue terminal sessions. The format
//! is not documented, so everything here is tolerant of missing fields.

use std::{
    fs::File,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use serde_json::Value;

use super::{History, TerminalSession};
use crate::{
    events::{Role, ToolStatus},
    transcript::Entry,
};

const LISTED: usize = 50;
const KEPT: usize = 600;
/// What headless runs (Antro's own included) record as their entry point.
const HEADLESS: &str = "sdk-cli";

pub fn config_dir() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".claude")))
        .unwrap_or_default()
}

fn session_files(root: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(root.join("projects"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|dir| std::fs::read_dir(dir.path()).ok())
        .flatten()
        .filter_map(Result::ok)
        .map(|file| file.path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .collect()
}

fn records(path: &Path) -> impl Iterator<Item = Value> {
    File::open(path)
        .into_iter()
        .flat_map(|f| BufReader::new(f).lines().map_while(Result::ok))
        .filter_map(|line| serde_json::from_str(&line).ok())
}

fn modified_ms(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0))
}

/// Removes `<tag>…</tag>` blocks.
fn without(text: &str, tag: &str) -> String {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut rest = text;
    let mut out = String::new();
    while let Some(start) = rest.find(&open) {
        out.push_str(&rest[..start]);
        match rest[start..].find(&close) {
            Some(end) => rest = &rest[start + end + close.len()..],
            None => rest = "",
        }
    }
    out.push_str(rest);
    out
}

/// What the person actually typed, without the wrappers the CLI adds around it.
fn typed(text: &str) -> Option<String> {
    if let Some((_, after)) = text.split_once("<command-name>") {
        let name = after.split_once("</command-name>")?.0.trim();
        let args = text
            .split_once("<command-args>")
            .and_then(|(_, a)| a.split_once("</command-args>"))
            .map_or("", |(a, _)| a.trim());
        return Some(format!("{name} {args}").trim_end().to_owned());
    }
    let mut clean = text.to_owned();
    for tag in [
        "system-reminder",
        "local-command-caveat",
        "local-command-stdout",
        "task-notification",
    ] {
        clean = without(&clean, tag);
    }
    let clean = clean.trim();
    (!clean.is_empty()).then(|| clean.to_owned())
}

/// Messages that belong to the visible conversation.
fn visible(record: &Value) -> bool {
    matches!(record["type"].as_str(), Some("user" | "assistant"))
        && record["isSidechain"] != true
        && record["isMeta"] != true
        && record["isCompactSummary"] != true
}

fn result_text(content: &Value) -> String {
    let text = match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    };
    text.chars().take(20_000).collect()
}

pub fn list(root: &Path) -> Vec<TerminalSession> {
    let mut files = session_files(root);
    files.sort_by_key(|f| std::cmp::Reverse(modified_ms(f)));
    files
        .iter()
        .filter_map(|file| summarise(file))
        .take(LISTED)
        .collect()
}

/// `None` for headless sessions and ones with nothing the person said.
fn summarise(file: &Path) -> Option<TerminalSession> {
    let native_id = file.file_stem()?.to_str()?.to_owned();
    let mut cwd = None;
    let mut named = None;
    let mut first = None;
    let mut interactive = false;
    for record in records(file) {
        if let Some(title) = record["customTitle"]
            .as_str()
            .or_else(|| record["aiTitle"].as_str())
        {
            named = Some(title.to_owned());
        }
        if !visible(&record) {
            continue;
        }
        interactive |= record["entrypoint"] != HEADLESS;
        if cwd.is_none() {
            cwd = record["cwd"].as_str().map(str::to_owned);
        }
        if first.is_none() && record["type"] == "user" {
            let content = &record["message"]["content"];
            let text = content
                .as_str()
                .or_else(|| content.as_array()?.iter().find_map(|b| b["text"].as_str()));
            first = text.and_then(typed).filter(|t| !t.starts_with('/'));
        }
    }
    let cwd = cwd.filter(|c| Path::new(c).is_dir())?;
    let title: String = named.or(first)?.chars().take(80).collect();
    interactive.then(|| TerminalSession {
        native_id,
        title,
        cwd,
        updated_at: modified_ms(file),
    })
}

fn find(root: &Path, native_id: &str) -> Option<PathBuf> {
    // The id becomes a file name, so nothing path-like is accepted.
    if native_id.is_empty()
        || !native_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return None;
    }
    let name = format!("{native_id}.jsonl");
    session_files(root)
        .into_iter()
        .find(|f| f.file_name().is_some_and(|n| n == name.as_str()))
}

pub fn stamp(root: &Path, native_id: &str) -> Option<i64> {
    find(root, native_id).map(|file| modified_ms(&file))
}

/// The conversation on disk. `terminal_mark` changes only when someone writes from a
/// terminal, so Antro's own turns never count as outside changes.
pub fn history(root: &Path, native_id: &str) -> Option<History> {
    let mut history = History::default();
    for record in records(&find(root, native_id)?) {
        if !visible(&record) {
            continue;
        }
        let uuid = record["uuid"].as_str().unwrap_or_default();
        if record["entrypoint"] != HEADLESS {
            history.terminal_mark = Some(uuid.to_owned());
        }
        let role = if record["type"] == "user" {
            Role::User
        } else {
            Role::Assistant
        };
        let content = &record["message"]["content"];
        let blocks = match content {
            Value::String(text) => vec![serde_json::json!({ "type": "text", "text": text })],
            Value::Array(blocks) => blocks.clone(),
            _ => Vec::new(),
        };
        for (index, block) in blocks.iter().enumerate() {
            match block["type"].as_str() {
                Some("text") => {
                    let raw = block["text"].as_str().unwrap_or_default();
                    let text = match role {
                        Role::User => typed(raw),
                        Role::Assistant => Some(raw.to_owned()).filter(|t| !t.trim().is_empty()),
                    };
                    if let Some(content) = text {
                        history.entries.push(Entry::Message {
                            id: format!("{uuid}:{index}"),
                            role,
                            content,
                        });
                    }
                }
                Some("tool_use") => history.entries.push(Entry::Tool {
                    id: block["id"].as_str().unwrap_or_default().to_owned(),
                    name: block["name"].as_str().unwrap_or_default().to_owned(),
                    input: block["input"].clone(),
                    status: ToolStatus::Stopped,
                    output: String::new(),
                }),
                Some("tool_result") => {
                    let call = block["tool_use_id"].as_str().unwrap_or_default();
                    let found = history.entries.iter_mut().rev().find_map(|e| match e {
                        Entry::Tool {
                            id, status, output, ..
                        } if id == call => Some((status, output)),
                        _ => None,
                    });
                    if let Some((status, output)) = found {
                        *status = if block["is_error"] == true {
                            ToolStatus::Error
                        } else {
                            ToolStatus::Ok
                        };
                        *output = result_text(&block["content"]);
                    }
                }
                _ => {}
            }
        }
    }
    let excess = history.entries.len().saturating_sub(KEPT);
    history.entries.drain(..excess);
    Some(history)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn write(root: &Path, id: &str, lines: &[Value]) {
        let dir = root.join("projects/-x");
        std::fs::create_dir_all(&dir).unwrap();
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(dir.join(format!("{id}.jsonl")), text).unwrap();
    }

    fn record(kind: &str, uuid: &str, entry: &str, cwd: &Path, content: Value) -> Value {
        json!({ "type": kind, "uuid": uuid, "entrypoint": entry, "cwd": cwd,
                "message": { "content": content } })
    }

    #[test]
    fn reads_a_terminal_conversation() {
        let root = tempfile::tempdir().unwrap();
        let cwd = root.path();
        write(
            cwd,
            "abc-1",
            &[
                record(
                    "user",
                    "u0",
                    "cli",
                    cwd,
                    json!("<local-command-caveat>x</local-command-caveat>"),
                ),
                record(
                    "user",
                    "u1",
                    "cli",
                    cwd,
                    json!("fix it <system-reminder>secret</system-reminder>"),
                ),
                record(
                    "assistant",
                    "a1",
                    "cli",
                    cwd,
                    json!([{ "type": "thinking" },
                    { "type": "tool_use", "id": "t", "name": "Read", "input": {} }]),
                ),
                record(
                    "user",
                    "u2",
                    "cli",
                    cwd,
                    json!([{ "type": "tool_result", "tool_use_id": "t", "content": "ok" }]),
                ),
                record(
                    "assistant",
                    "a2",
                    "sdk-cli",
                    cwd,
                    json!([{ "type": "text", "text": "done" }]),
                ),
                json!({ "type": "ai-title", "aiTitle": "Fixing it" }),
            ],
        );
        write(
            cwd,
            "headless",
            &[record("user", "h", "sdk-cli", cwd, json!("probe"))],
        );

        let listed = list(cwd);
        assert_eq!(listed.len(), 1);
        assert_eq!(
            (listed[0].native_id.as_str(), listed[0].title.as_str()),
            ("abc-1", "Fixing it")
        );

        let history = history(cwd, "abc-1").unwrap();
        // The headless reply does not move the mark.
        assert_eq!(history.terminal_mark.as_deref(), Some("u2"));
        assert!(matches!(&history.entries[..], [
            Entry::Message { content: asked, .. },
            Entry::Tool { status: ToolStatus::Ok, .. },
            Entry::Message { content: answer, .. },
        ] if asked == "fix it" && answer == "done"));
        assert!(super::history(cwd, "../abc-1").is_none());
    }

    #[test]
    fn slash_commands_read_as_typed() {
        let wrapped = "<command-name>/model</command-name><command-args>opus</command-args>";
        assert_eq!(typed(wrapped).as_deref(), Some("/model opus"));
    }
}
