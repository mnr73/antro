//! Claude Code over `-p --input-format stream-json --output-format stream-json`.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};

use std::sync::Arc;

use serde_json::{json, Value};

use super::{
    claude_account, claude_history, AccountReport, AgentAdapter, Approval, Capabilities, Details,
    Detection, History, LaunchConfig, Output, TerminalSession, Translator,
};
use crate::events::{AntroEvent, Decision, LogLevel, Role, ToolStatus};

/// The version the fixtures were recorded with.
pub const MIN_VERSION: [u32; 3] = [2, 1, 358];
const MAX_TOOL_OUTPUT: usize = 20_000;

const CREDENTIAL_ENV: [&str; 4] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "CLAUDE_CODE_OAUTH_TOKEN",
];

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
    config_dir: PathBuf,
    /// Set for an extra account only; the default one must not get the variable at all.
    account_dir: Option<PathBuf>,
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
            config_dir: claude_history::config_dir(),
            account_dir: None,
        }
    }

    /// For tests: where conversations are read from.
    pub fn with_config_dir(mut self, dir: PathBuf) -> Self {
        self.config_dir = dir;
        self
    }

    fn base(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.prefix_args);
        for name in NESTING_ENV {
            command.env_remove(name);
        }
        if let Some(dir) = &self.account_dir {
            // A key or endpoint inherited from the desktop would override this sign-in.
            for name in CREDENTIAL_ENV {
                command.env_remove(name);
            }
            command.env("CLAUDE_CONFIG_DIR", dir);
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
            permissions: true,
            multi_dir: true,
            steering: true,
            accounts: true,
            approvals: &Approval::ALL, // Phase 6
            account: true,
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

    fn account(&self) -> Option<Result<AccountReport, String>> {
        Some(claude_account::fetch(self.base()))
    }

    fn details(&self, config: &LaunchConfig) -> Option<Result<Details, String>> {
        Some(claude_account::details(self.command(config)))
    }

    fn for_account(&self, config_dir: &Path) -> Option<Arc<dyn AgentAdapter>> {
        Some(Arc::new(Self {
            program: self.program.clone(),
            prefix_args: self.prefix_args.clone(),
            config_dir: config_dir.to_owned(),
            account_dir: Some(config_dir.to_owned()),
        }))
    }

    fn default_config_dir(&self) -> Option<PathBuf> {
        Some(self.config_dir.clone())
    }

    fn terminal_sessions(&self) -> Vec<TerminalSession> {
        claude_history::list(&self.config_dir)
    }

    fn history_stamp(&self, native_id: &str) -> Option<i64> {
        claude_history::stamp(&self.config_dir, native_id)
    }

    fn history(&self, native_id: &str) -> Option<History> {
        claude_history::history(&self.config_dir, native_id)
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
            // Says when a message sent mid-turn has been taken up.
            "--replay-user-messages",
            // Prompts come to us as `control_request` lines, the Agent SDK's transport.
            "--permission-prompts",
            "host",
            "--permission-prompt-tool",
            "stdio",
            // Needs an answer form we do not have; the agent asks in chat instead.
            "--disallowedTools",
            "AskUserQuestion",
        ]);
        // Always given, to override any laxer default in user settings.
        let mode = permission_mode(config.approval);
        command.args(["--permission-mode", mode]);
        for dir in &config.add_dirs {
            command.arg(format!("--add-dir={}", dir.display()));
        }
        if let Some(model) = &config.model {
            command.arg(format!("--model={model}"));
        }
        if let Some(effort) = &config.effort {
            command.arg(format!("--effort={effort}"));
        }
        if let Some(id) = &config.resume {
            command.arg(format!("--resume={id}"));
        }
        command
    }

    fn translator(&self, session_id: &str, _config: &LaunchConfig) -> Box<dyn Translator> {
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
    /// Open permission requests by request id.
    pending: HashMap<String, Pending>,
    /// Messages sent mid-turn that the CLI has not taken up yet.
    steered: Vec<String>,
    mode_changes: u32,
}

struct Pending {
    tool_use_id: String,
    input: Value,
    /// Updates that "allow for session" would apply.
    session_updates: Vec<Value>,
}

/// Narrows the CLI's suggestions to what the card can state truthfully.
///
/// Its list also widens directory access and switches to `acceptEdits` alongside a
/// single shell command, so it is never applied wholesale, and nothing is ever
/// written to a settings file.
fn session_option(suggestions: &Value) -> Option<(String, Vec<Value>)> {
    let list = suggestions.as_array()?;
    let mut scope = Vec::new();
    let mut updates = Vec::new();
    for item in list {
        if item["type"] != "addRules" || item["behavior"] != "allow" {
            continue;
        }
        for rule in item["rules"].as_array()? {
            let tool = rule["toolName"].as_str()?;
            scope.push(match rule["ruleContent"].as_str() {
                Some(content) => format!("{tool}({content})"),
                None => format!("every {tool} call"),
            });
        }
        let mut update = item.clone();
        update["destination"] = "session".into();
        updates.push(update);
    }
    if !updates.is_empty() {
        return Some((scope.join(", "), updates));
    }
    list.iter()
        .any(|i| i["type"] == "setMode" && i["mode"] == "acceptEdits")
        .then(|| {
            let update =
                json!({ "type": "setMode", "mode": "acceptEdits", "destination": "session" });
            ("all file edits".to_owned(), vec![update])
        })
}

/// The CLI's name for a mode. `All` stays `default`: the requests must still reach Antro, which
/// answers and records them.
fn permission_mode(approval: Approval) -> &'static str {
    match approval {
        Approval::Ask | Approval::All => "default",
        Approval::Edits => "acceptEdits",
        Approval::Auto => "auto",
    }
}

fn control_response(request_id: &str, body: Value) -> String {
    let mut response = body;
    response["request_id"] = request_id.into();
    format!(
        "{}\n",
        json!({ "type": "control_response", "response": response })
    )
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

    fn control_request(&mut self, event: &Value, out: &mut Vec<Output>) {
        let Some(request_id) = event["request_id"].as_str() else {
            return;
        };
        let request = &event["request"];
        if request["subtype"] != "can_use_tool" {
            // Answer anyway so the agent is not left waiting.
            let body = json!({ "subtype": "error", "error": "not supported by Antro" });
            out.push(Output::Reply(control_response(request_id, body)));
            return;
        }
        let (session_scope, session_updates) =
            match session_option(&request["permission_suggestions"]) {
                Some((scope, updates)) => (Some(scope), updates),
                None => (None, Vec::new()),
            };
        self.pending.insert(
            request_id.into(),
            Pending {
                tool_use_id: request["tool_use_id"].as_str().unwrap_or_default().into(),
                input: request["input"].clone(),
                session_updates,
            },
        );
        out.push(Output::Event(AntroEvent::PermissionRequest {
            session_id: self.session_id.clone(),
            request_id: request_id.into(),
            tool: request["tool_name"].as_str().unwrap_or_default().into(),
            input: request["input"].clone(),
            description: request["description"].as_str().unwrap_or_default().into(),
            session_scope,
        }));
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
        } else if !self.produced_output && event["num_turns"] != 0 {
            // Exit code 0 with nothing to show is a failure (feasibility §3).
            Some("the agent returned no output".into())
        } else {
            None
        };
        self.produced_output = false;
        if error.is_some() {
            self.steered.clear();
        }
        // A message that arrived too late for this answer gets one of its own next.
        if self.steered.is_empty() {
            out.push(Output::TurnEnd { error });
        }
    }
}

impl Translator for ClaudeTranslator {
    fn input(&mut self, text: &str) -> String {
        let message = json!({
            "type": "user",
            "message": { "role": "user", "content": [{ "type": "text", "text": text }] },
        });
        format!("{message}\n")
    }

    fn steer(&mut self, text: &str) -> Option<String> {
        self.steered.push(text.to_owned());
        Some(self.input(text))
    }

    fn set_approval(&mut self, approval: Approval) -> Option<String> {
        self.mode_changes += 1;
        let request = json!({
            "type": "control_request",
            "request_id": format!("antro-mode-{}", self.mode_changes),
            "request": { "subtype": "set_permission_mode", "mode": permission_mode(approval) },
        });
        Some(format!("{request}\n"))
    }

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
        if event["type"] == "user" && event["isReplay"] == true {
            let text = text_of(&event["message"]["content"]);
            if let Some(i) = self.steered.iter().position(|s| *s == text) {
                self.steered.remove(i);
            }
            return out;
        }
        match event["type"].as_str() {
            Some("control_response") => {
                let response = &event["response"];
                let ours = response["request_id"]
                    .as_str()
                    .is_some_and(|id| id.starts_with("antro-mode-"));
                if ours && response["subtype"] == "error" {
                    out.push(Output::Event(AntroEvent::Log {
                        session_id: Some(self.session_id.clone()),
                        level: LogLevel::Error,
                        source: "claude".into(),
                        message: format!("the approval mode did not change: {}", response["error"]),
                    }));
                }
                return out;
            }
            Some("control_request") => {
                self.control_request(&event, &mut out);
                return out;
            }
            Some("control_cancel_request") => {
                let id = event["request_id"].as_str().unwrap_or_default();
                if self.pending.remove(id).is_some() {
                    out.push(Output::Event(AntroEvent::PermissionResolved {
                        session_id: self.session_id.clone(),
                        request_id: id.into(),
                        decision: Decision::Cancelled,
                    }));
                }
                return out;
            }
            _ => {}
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

    fn answer(&mut self, request_id: &str, decision: Decision) -> Option<String> {
        let pending = self.pending.remove(request_id)?;
        let answer = match decision {
            Decision::Allow | Decision::AllowAuto => {
                json!({ "behavior": "allow", "updatedInput": pending.input })
            }
            Decision::AllowSession => {
                let mut body = json!({ "behavior": "allow", "updatedInput": pending.input });
                if !pending.session_updates.is_empty() {
                    body["updatedPermissions"] = pending.session_updates.into();
                }
                body
            }
            Decision::Reject | Decision::Cancelled => {
                self.denied.insert(pending.tool_use_id);
                json!({ "behavior": "deny", "message": "The user rejected this request." })
            }
        };
        let body = json!({ "subtype": "success", "response": answer });
        Some(control_response(request_id, body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOOLS: &str = include_str!("../../tests/fixtures/claude/tools.jsonl");
    const RESUME: &str = include_str!("../../tests/fixtures/claude/resume.jsonl");

    fn replay(fixture: &str) -> Vec<Output> {
        let mut translator = ClaudeCodeAdapter::default().translator("s", &config());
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

    fn config() -> LaunchConfig {
        LaunchConfig {
            cwd: "/".into(),
            model: None,
            effort: None,
            approval: Approval::Ask,
            resume: None,
            add_dirs: Vec::new(),
        }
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
        let mut translator = ClaudeCodeAdapter::default().translator("s", &config());
        let silent = translator.line(r#"{"type":"result","subtype":"success","is_error":false}"#);
        assert!(matches!(
            silent.last(),
            Some(Output::TurnEnd { error: Some(_) })
        ));
        // e.g. /compact: no model turn, so silence is not a failure.
        let local = translator
            .line(r#"{"type":"result","subtype":"success","is_error":false,"num_turns":0}"#);
        assert_eq!(local.last(), Some(&Output::TurnEnd { error: None }));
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
            effort: None,
            approval: Approval::Ask,
            resume: None,
            add_dirs: Vec::new(),
        });
        let args: Vec<_> = command.get_args().map(|a| a.to_string_lossy()).collect();
        assert!(!args.iter().any(|a| a.starts_with("--dangerously")));
        assert!(args
            .windows(2)
            .any(|w| w == ["--permission-mode", "default"]));
    }

    const PERMISSIONS: &str = include_str!("../../tests/fixtures/claude/permissions.jsonl");

    fn request_ids(outputs: &[Output]) -> Vec<(String, Option<String>)> {
        outputs
            .iter()
            .filter_map(|o| match o {
                Output::Event(AntroEvent::PermissionRequest {
                    request_id,
                    session_scope,
                    ..
                }) => Some((request_id.clone(), session_scope.clone())),
                _ => None,
            })
            .collect()
    }

    fn answer_of(translator: &mut dyn Translator, id: &str, decision: Decision) -> Value {
        let line = translator.answer(id, decision).unwrap();
        serde_json::from_str::<Value>(&line).unwrap()["response"]["response"].clone()
    }

    #[test]
    fn recorded_permission_requests_offer_only_narrow_session_grants() {
        let mut translator = ClaudeCodeAdapter::default().translator("s", &config());
        let outputs: Vec<_> = PERMISSIONS
            .lines()
            .flat_map(|l| translator.line(l))
            .collect();
        let requests = request_ids(&outputs);
        let scopes: Vec<_> = requests.iter().map(|(_, s)| s.as_deref()).collect();
        assert_eq!(
            scopes,
            [
                Some("Bash(touch one.txt)"),
                Some("Bash(mkdir denied_dir)"),
                Some("all file edits")
            ]
        );

        let shell = answer_of(translator.as_mut(), &requests[0].0, Decision::AllowSession);
        assert_eq!(shell["behavior"], "allow");
        assert_eq!(shell["updatedInput"]["command"], "touch one.txt");
        let updates = shell["updatedPermissions"].as_array().unwrap();
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0]["type"], "addRules");
        assert_eq!(updates[0]["destination"], "session");

        let rejected = answer_of(translator.as_mut(), &requests[1].0, Decision::Reject);
        assert_eq!(rejected["behavior"], "deny");
        let once = answer_of(translator.as_mut(), &requests[2].0, Decision::Allow);
        assert!(once.get("updatedPermissions").is_none());
        assert!(translator.answer(&requests[2].0, Decision::Allow).is_none());
    }

    #[test]
    fn unknown_control_requests_are_answered() {
        let mut translator = ClaudeCodeAdapter::default().translator("s", &config());
        let out = translator
            .line(r#"{"type":"control_request","request_id":"r","request":{"subtype":"other"}}"#);
        assert!(matches!(&out[..], [Output::Reply(line)] if line.contains("error")));
    }

    #[test]
    fn version_gate() {
        assert_eq!(parse_version("2.1.358 (Claude Code)"), Some([2, 1, 358]));
        assert!([2, 2, 0] >= MIN_VERSION && [2, 1, 9] < MIN_VERSION);
    }

    #[test]
    fn a_turn_stays_open_until_a_steered_message_is_taken_up() {
        let mut t = ClaudeTranslator::default();
        let ends = |out: Vec<Output>| out.iter().any(|o| matches!(o, Output::TurnEnd { .. }));
        let done = r#"{"type":"result","subtype":"success","num_turns":0}"#;
        assert!(t.steer("also this").unwrap().contains("also this"));
        assert!(!ends(t.line(done)), "the message has not been read yet");
        t.line(r#"{"type":"user","isReplay":true,"message":{"content":[{"type":"text","text":"also this"}]}}"#);
        assert!(ends(t.line(done)));
    }
}
