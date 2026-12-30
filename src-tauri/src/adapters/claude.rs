//! Claude Code over `-p --input-format stream-json --output-format stream-json`.

use std::{collections::HashSet, ffi::OsString, path::PathBuf, process::Command};

use serde_json::{json, Value};

use super::{AgentAdapter, Capabilities, Detection, LaunchConfig, Output, Translator};
use crate::events::{AntroEvent, Role, ToolStatus};

/// The version the fixtures were recorded with.
pub const MIN_VERSION: [u32; 3] = [2, 1, 358];
const MAX_TOOL_OUTPUT: usize = 20_000;

/// Markers a parent Claude session leaves behind; the child must not think it is nested.
const NESTING_ENV: [&str; 8] = [
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_PID",
];

pub struct ClaudeCodeAdapter {
    program: OsString,
    prefix_args: Vec<OsString>,
}

impl Default for ClaudeCodeAdapter {
    fn default() -> Self {
        Self::with_program(find_program(), Vec::new())
    }
}

/// Desktop launchers often start apps without `~/.local/bin` on `PATH`.
fn find_program() -> OsString {
    let on_path = std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("claude").is_file()));
    if !on_path {
        if let Some(home) = std::env::var_os("HOME") {
            let local = PathBuf::from(home).join(".local/bin/claude");
            if local.is_file() {
                return local.into();
            }
        }
    }
    "claude".into()
}

impl ClaudeCodeAdapter {
    pub fn with_program(program: OsString, prefix_args: Vec<OsString>) -> Self {
        Self {
            program,
            prefix_args,
        }
    }

    fn base(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.prefix_args);
        for name in NESTING_ENV {
            command.env_remove(name);
        }
        command
    }

    fn run(&self, args: &[&str]) -> Option<String> {
        let out = self.base().args(args).output().ok()?;
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

fn parse_version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split_whitespace().next()?.split('.').map(str::parse);
    Some([
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    ])
}

impl AgentAdapter for ClaudeCodeAdapter {
    fn id(&self) -> &'static str {
        "claude"
    }

    fn display_name(&self) -> &'static str {
        "Claude Code"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            streaming: true,
            resume: true,
            model_selection: true,
            permissions: false, // Phase 3
            multi_dir: false,   // Phase 6
        }
    }

    fn detect(&self) -> Detection {
        let version = self.run(&["--version"]).and_then(|v| parse_version(&v));
        // Only the boolean is read; account details stay with the CLI (ADR 0003).
        let signed_in = version.and_then(|_| {
            let status: Value = serde_json::from_str(&self.run(&["auth", "status"])?).ok()?;
            status["loggedIn"].as_bool()
        });
        Detection {
            installed: version.is_some(),
            version: version.map(|[a, b, c]| format!("{a}.{b}.{c}")),
            supported: version.is_some_and(|v| v >= MIN_VERSION),
            signed_in,
        }
    }

    fn command(&self, config: &LaunchConfig) -> Command {
        let mut command = self.base();
        command.current_dir(&config.cwd).args([
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            // Override any laxer default in user settings. With nobody to answer
            // prompts yet, whatever needs approval is denied by the agent itself.
            "--permission-mode",
            "default",
            "--permission-prompts",
            "none",
        ]);
        if let Some(model) = &config.model {
            command.arg(format!("--model={model}"));
        }
        if let Some(id) = &config.resume {
            command.arg(format!("--resume={id}"));
        }
        command
    }

    fn encode_input(&self, text: &str) -> String {
        let message = json!({
            "type": "user",
            "message": { "role": "user", "content": [{ "type": "text", "text": text }] },
        });
        format!("{message}\n")
    }

    fn translator(&self, session_id: &str) -> Box<dyn Translator> {
        Box::new(ClaudeTranslator {
            session_id: session_id.to_owned(),
            ..Default::default()
        })
    }
}

#[derive(Default)]
struct ClaudeTranslator {
    session_id: String,
    native_id: Option<String>,
    api_message: String,
    /// Id of the text block being streamed.
    open_text: Option<String>,
    unstreamed: u32,
    denied: HashSet<String>,
    produced_output: bool,
}

fn text_of(content: &Value) -> String {
    let mut text = match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    };
    if let Some((end, _)) = text.char_indices().nth(MAX_TOOL_OUTPUT) {
        text.truncate(end);
        text.push_str("\n… output truncated");
    }
    text
}

impl ClaudeTranslator {
    fn stream_event(&mut self, event: &Value, out: &mut Vec<Output>) {
        match event["type"].as_str() {
            Some("message_start") => {
                self.api_message = event["message"]["id"].as_str().unwrap_or_default().into();
            }
            Some("content_block_start") if event["content_block"]["type"] == "text" => {
                self.open_text = Some(format!("{}:{}", self.api_message, event["index"]));
            }
            Some("content_block_delta") if event["delta"]["type"] == "text_delta" => {
                if let (Some(id), Some(delta)) = (&self.open_text, event["delta"]["text"].as_str())
                {
                    out.push(Output::Event(AntroEvent::MessageDelta {
                        session_id: self.session_id.clone(),
                        message_id: id.clone(),
                        role: Role::Assistant,
                        text_delta: delta.into(),
                    }));
                }
            }
            _ => {}
        }
    }

    fn assistant(&mut self, message: &Value, out: &mut Vec<Output>) {
        for block in message["content"].as_array().into_iter().flatten() {
            match block["type"].as_str() {
                Some("text") => {
                    let Some(content) = block["text"].as_str().filter(|t| !t.is_empty()) else {
                        continue;
                    };
                    let message_id = self.open_text.take().unwrap_or_else(|| {
                        self.unstreamed += 1;
                        let api = message["id"].as_str().unwrap_or_default();
                        format!("{api}:full-{}", self.unstreamed)
                    });
                    self.produced_output = true;
                    out.push(Output::Event(AntroEvent::MessageComplete {
                        session_id: self.session_id.clone(),
                        message_id,
                        role: Role::Assistant,
                        content: content.into(),
                    }));
                }
                Some("tool_use") => {
                    self.produced_output = true;
                    out.push(Output::Event(AntroEvent::ToolStart {
                        session_id: self.session_id.clone(),
                        call_id: block["id"].as_str().unwrap_or_default().into(),
                        name: block["name"].as_str().unwrap_or_default().into(),
                        input: block["input"].clone(),
                    }));
                }
                _ => {}
            }
        }
    }

    fn tool_results(&mut self, message: &Value, out: &mut Vec<Output>) {
        for block in message["content"].as_array().into_iter().flatten() {
            if block["type"] != "tool_result" {
                continue;
            }
            let call_id = block["tool_use_id"].as_str().unwrap_or_default();
            let status = if self.denied.remove(call_id) {
                ToolStatus::Denied
            } else if block["is_error"] == true {
                ToolStatus::Error
            } else {
                ToolStatus::Ok
            };
            out.push(Output::Event(AntroEvent::ToolEnd {
                session_id: self.session_id.clone(),
                call_id: call_id.into(),
                status,
                output: text_of(&block["content"]),
            }));
        }
    }

    fn result(&mut self, event: &Value, out: &mut Vec<Output>) {
        let usage = &event["usage"];
        let count = |key: &str| usage[key].as_u64().unwrap_or(0);
        out.push(Output::Event(AntroEvent::Usage {
            session_id: self.session_id.clone(),
            tokens_in: count("input_tokens")
                + count("cache_read_input_tokens")
                + count("cache_creation_input_tokens"),
            tokens_out: count("output_tokens"),
            cost: event["total_cost_usd"].as_f64(),
        }));
        let failed = event["is_error"] == true || event["subtype"] != "success";
        let error = if failed {
            let detail = event["result"].as_str().filter(|s| !s.is_empty());
            let kind = event["subtype"].as_str().unwrap_or("error");
            Some(detail.unwrap_or(kind).to_owned())
        } else if !self.produced_output {
            // Exit code 0 with nothing to show is a failure (feasibility §3).
            Some("the agent returned no output".into())
        } else {
            None
        };
        self.produced_output = false;
        out.push(Output::TurnEnd { error });
    }
}

impl Translator for ClaudeTranslator {
    fn line(&mut self, line: &str) -> Vec<Output> {
        let mut out = Vec::new();
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            return out;
        };
        if let Some(id) = event["session_id"].as_str() {
            if event["type"] == "system" && self.native_id.as_deref() != Some(id) {
                self.native_id = Some(id.into());
                out.push(Output::NativeSession(id.into()));
            }
        }
        // Subagent chatter is summarised by the parent's tool result.
        if event["parent_tool_use_id"].is_string() {
            return out;
        }
        match event["type"].as_str() {
            Some("stream_event") => self.stream_event(&event["event"], &mut out),
            Some("assistant") => self.assistant(&event["message"], &mut out),
            Some("user") => self.tool_results(&event["message"], &mut out),
            Some("result") => self.result(&event, &mut out),
            Some("system") if event["subtype"] == "permission_denied" => {
                if let Some(id) = event["tool_use_id"].as_str() {
                    self.denied.insert(id.into());
                }
            }
            _ => {}
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOOLS: &str = include_str!("../../tests/fixtures/claude/tools.jsonl");
    const RESUME: &str = include_str!("../../tests/fixtures/claude/resume.jsonl");

    fn replay(fixture: &str) -> Vec<Output> {
        let mut translator = ClaudeCodeAdapter::default().translator("s");
        fixture.lines().flat_map(|l| translator.line(l)).collect()
    }

    /// One token per event, deltas collapsed, so the whole contract reads at a glance.
    fn summary(outputs: &[Output]) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for output in outputs {
            let line = match output {
                Output::NativeSession(_) => "native".into(),
                Output::TurnEnd { error } => format!("end {}", error.is_none()),
                Output::Event(AntroEvent::MessageDelta { .. }) => "delta".into(),
                Output::Event(AntroEvent::MessageComplete { .. }) => "message".into(),
                Output::Event(AntroEvent::ToolStart { name, .. }) => format!("start {name}"),
                Output::Event(AntroEvent::ToolEnd { status, .. }) => format!("tool {status:?}"),
                Output::Event(AntroEvent::Usage { .. }) => "usage".into(),
                other => format!("{other:?}"),
            };
            if !(line == "delta" && lines.last() == Some(&line)) {
                lines.push(line);
            }
        }
        lines
    }

    #[test]
    fn recorded_turns_replay_into_antro_events() {
        assert_eq!(
            summary(&replay(TOOLS)),
            [
                "native",
                "start Read",
                "tool Ok",
                "delta",
                "message",
                "usage",
                "end true",
                "start Bash",
                "tool Denied",
                "delta",
                "message",
                "usage",
                "end true",
            ]
        );
        assert_eq!(
            summary(&replay(RESUME)),
            ["native", "delta", "message", "usage", "end true"]
        );
    }

    #[test]
    fn deltas_join_into_the_completed_message() {
        let mut streamed = std::collections::HashMap::<String, String>::new();
        for output in replay(TOOLS) {
            match output {
                Output::Event(AntroEvent::MessageDelta {
                    message_id,
                    text_delta,
                    ..
                }) => streamed
                    .entry(message_id)
                    .or_default()
                    .push_str(&text_delta),
                Output::Event(AntroEvent::MessageComplete {
                    message_id,
                    content,
                    ..
                }) => assert_eq!(streamed.get(&message_id), Some(&content)),
                _ => {}
            }
        }
        assert_eq!(streamed.len(), 2);
    }

    #[test]
    fn silent_success_and_errors_fail_the_turn() {
        let mut translator = ClaudeCodeAdapter::default().translator("s");
        let silent = translator.line(r#"{"type":"result","subtype":"success","is_error":false}"#);
        assert!(matches!(
            silent.last(),
            Some(Output::TurnEnd { error: Some(_) })
        ));
        let failed = translator.line(
            r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in"}"#,
        );
        assert_eq!(
            failed.last(),
            Some(&Output::TurnEnd {
                error: Some("Not logged in".into())
            })
        );
    }

    #[test]
    fn never_asks_to_skip_permissions() {
        let command = ClaudeCodeAdapter::default().command(&LaunchConfig {
            cwd: "/".into(),
            model: Some("--dangerously-skip-permissions".into()),
            resume: None,
        });
        let args: Vec<_> = command.get_args().map(|a| a.to_string_lossy()).collect();
        assert!(!args.iter().any(|a| a.starts_with("--dangerously")));
        assert!(args
            .windows(2)
            .any(|w| w == ["--permission-mode", "default"]));
    }

    #[test]
    fn version_gate() {
        assert_eq!(parse_version("2.1.358 (Claude Code)"), Some([2, 1, 358]));
        assert!([2, 2, 0] >= MIN_VERSION && [2, 1, 9] < MIN_VERSION);
    }
}
