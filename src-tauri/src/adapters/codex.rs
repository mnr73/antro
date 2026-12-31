//! Codex over its app server: `codex app-server`, JSON-RPC on stdio. The user signs in with the
//! CLI itself; no credential passes through here.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    ffi::OsString,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

use serde_json::{json, Value};

use super::{
    AccountReport, AgentAdapter, Approval, Capabilities, Detection, Fact, LaunchConfig, Meter,
    NamedItem, Output, Translator,
};
use crate::events::{AntroEvent, Decision, Role, ToolStatus};

/// The oldest version this adapter was tried against.
const MIN_VERSION: [u32; 3] = [0, 180, 0];
const TIMEOUT: Duration = Duration::from_secs(30);

pub struct CodexAdapter {
    program: OsString,
}

impl Default for CodexAdapter {
    fn default() -> Self {
        // The installer's folder is often missing from a desktop session's PATH.
        let installed = std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(".local/bin/codex"))
            .filter(|p| p.is_file());
        Self {
            program: installed.map_or_else(|| "codex".into(), PathBuf::into_os_string),
        }
    }
}

fn parse_version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split_whitespace().last()?.split('.').map(str::parse);
    Some([
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    ])
}

fn request(id: u64, method: &str, params: Value) -> String {
    format!(
        "{}\n",
        json!({ "id": id, "method": method, "params": params })
    )
}

fn initialize(id: u64) -> String {
    let client = json!({ "name": "antro", "title": "Antro", "version": env!("CARGO_PKG_VERSION") });
    request(id, "initialize", json!({ "clientInfo": client }))
}

const INITIALIZED: &str = "{\"method\":\"initialized\"}\n";

/// The policy and reviewer for a mode. The sandbox stays on in every one of them, and
/// "approve everything" is Antro answering the requests, so each one is still logged.
fn policy(approval: Approval) -> &'static str {
    match approval {
        // Codex decides what is worth asking about.
        Approval::Auto => "on-request",
        // Everything but the commands Codex knows to be read-only is asked about.
        Approval::Ask | Approval::Edits | Approval::All => "untrusted",
    }
}

fn text_input(text: &str) -> Value {
    json!([{ "type": "text", "text": text }])
}

/// A file change as readable text.
fn changes_text(changes: &Value) -> String {
    changes
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            format!(
                "{} {}\n{}",
                c["kind"]["type"].as_str().unwrap_or("change"),
                c["path"].as_str().unwrap_or_default(),
                c["diff"].as_str().unwrap_or_default()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The name and input of an item that is a tool call.
fn tool(item: &Value) -> Option<(String, Value)> {
    match item["type"].as_str()? {
        "commandExecution" => Some(("shell".into(), json!({ "command": item["command"] }))),
        "fileChange" => Some((
            "apply_patch".into(),
            json!({ "command": changes_text(&item["changes"]) }),
        )),
        "mcpToolCall" => Some((
            format!(
                "{}/{}",
                item["server"].as_str().unwrap_or("mcp"),
                item["tool"].as_str().unwrap_or("tool")
            ),
            item["arguments"].clone(),
        )),
        "webSearch" => Some(("web_search".into(), json!({ "query": item["query"] }))),
        _ => None,
    }
}

impl AgentAdapter for CodexAdapter {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn display_name(&self) -> &'static str {
        "Codex CLI"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            streaming: true,
            resume: true,
            model_selection: true,
            permissions: true,
            multi_dir: true,
            steering: true,
            accounts: false,
            approvals: &[Approval::Ask, Approval::Auto, Approval::All],
            account: true,
        }
    }

    fn detect(&self) -> Detection {
        let version = Command::new(&self.program)
            .arg("--version")
            .output()
            .ok()
            .and_then(|out| parse_version(&String::from_utf8_lossy(&out.stdout)));
        Detection {
            installed: version.is_some(),
            version: version.map(|[a, b, c]| format!("{a}.{b}.{c}")),
            supported: version.is_some_and(|v| v >= MIN_VERSION),
            // Only the exit code is looked at.
            signed_in: version.and_then(|_| {
                Command::new(&self.program)
                    .args(["login", "status"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .ok()
                    .map(|s| s.success())
            }),
        }
    }

    fn account(&self) -> Option<Result<AccountReport, String>> {
        Some(report(Command::new(&self.program)))
    }

    fn command(&self, config: &LaunchConfig) -> Command {
        let mut command = Command::new(&self.program);
        command.arg("app-server").current_dir(&config.cwd);
        command
    }

    fn translator(&self, session_id: &str, config: &LaunchConfig) -> Box<dyn Translator> {
        Box::new(AppServer::new(session_id, config))
    }
}

fn report(mut command: Command) -> Result<AccountReport, String> {
    let mut child = command
        .arg("app-server")
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start Codex: {e}"))?;
    let result = ask(&mut child);
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn ask(child: &mut std::process::Child) -> Result<AccountReport, String> {
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        return Err("Codex pipes are unavailable".into());
    };
    let (tx, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(message) = serde_json::from_str::<Value>(&line) {
                if tx.send(message).is_err() {
                    break;
                }
            }
        }
    });
    let mut send = |line: String| {
        stdin
            .write_all(line.as_bytes())
            .map_err(|e| format!("could not reach Codex: {e}"))
    };
    let wait = |id: u64| -> Result<Value, String> {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let mut message = lines
                .recv_timeout(left)
                .map_err(|_| "Codex did not answer".to_owned())?;
            if message["id"] == id && message.get("method").is_none() {
                return match message["error"]["message"].as_str() {
                    Some(error) => Err(error.to_owned()),
                    None => Ok(message["result"].take()),
                };
            }
        }
    };
    send(initialize(1))?;
    wait(1)?;
    send(INITIALIZED.to_owned())?;
    send(request(2, "model/list", json!({})))?;
    let models = wait(2)?;
    // Not there for an API key sign-in; the rest of the report still is.
    send(request(3, "account/rateLimits/read", Value::Null))?;
    let limits = wait(3).unwrap_or_default();
    Ok(account_report(&models, &limits["rateLimits"]))
}

fn account_report(models: &Value, limits: &Value) -> AccountReport {
    let efforts = |m: &Value| -> Vec<String> {
        m["supportedReasoningEfforts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e["reasoningEffort"].as_str().map(str::to_owned))
            .collect()
    };
    let mut list = Vec::new();
    for model in models["data"].as_array().into_iter().flatten() {
        let id = model["model"].as_str().unwrap_or_default().to_owned();
        let name = model["displayName"].as_str().unwrap_or(&id).to_owned();
        if model["isDefault"] == true {
            list.insert(
                0,
                NamedItem {
                    id: "default".into(),
                    name: "Default".into(),
                    description: name.clone(),
                    efforts: efforts(model),
                },
            );
        }
        list.push(NamedItem {
            id,
            name,
            description: model["description"].as_str().unwrap_or_default().to_owned(),
            efforts: efforts(model),
        });
    }
    let meters = ["primary", "secondary"]
        .iter()
        .filter_map(|key| {
            let window = &limits[key];
            let percent = window["usedPercent"].as_f64()?;
            let minutes = window["windowDurationMins"].as_u64().unwrap_or(0);
            Some(Meter {
                label: match minutes {
                    0 => "Usage limit".into(),
                    m if m % 1440 == 0 => format!("{}-day limit", m / 1440),
                    m => format!("{}-hour limit", m / 60),
                },
                percent,
                // Codex counts seconds.
                resets_at: window["resetsAt"]
                    .as_i64()
                    .map(|s| super::opencode_usage::iso(s * 1000)),
                severity: super::claude_account::severity(percent),
            })
        })
        .collect();
    AccountReport {
        facts: limits["planType"]
            .as_str()
            .map(|plan| Fact {
                label: "Plan".into(),
                value: plan.to_owned(),
            })
            .into_iter()
            .collect(),
        meters,
        models: list,
        ..AccountReport::default()
    }
}

/// What the request we are waiting on was for.
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Initialize,
    Open,
    Ready,
}

/// Token totals of the thread, as `(input, output)`.
type Tokens = (u64, u64);

struct AppServer {
    session_id: String,
    cwd: PathBuf,
    add_dirs: Vec<PathBuf>,
    model: Option<String>,
    effort: Option<String>,
    approval: Approval,
    resume: Option<String>,
    thread: String,
    turn: Option<String>,
    step: Step,
    next: u64,
    /// The request that opens the thread, then the one that starts the turn.
    waiting: u64,
    queued: VecDeque<String>,
    /// Messages being streamed: their ids and text so far.
    messages: HashMap<String, String>,
    produced: bool,
    started: HashSet<String>,
    /// File changes by item id; their approval request does not repeat them.
    changes: HashMap<String, Value>,
    /// Open permission requests: the JSON-RPC id to answer.
    asked: HashMap<String, Value>,
    /// The thread's totals before this turn, and now.
    usage: Option<(Tokens, Tokens)>,
}

impl AppServer {
    fn new(session_id: &str, config: &LaunchConfig) -> Self {
        Self {
            session_id: session_id.into(),
            cwd: config.cwd.clone(),
            add_dirs: config.add_dirs.clone(),
            model: config.model.clone(),
            effort: config.effort.clone(),
            approval: config.approval,
            resume: config.resume.clone(),
            thread: String::new(),
            turn: None,
            step: Step::Initialize,
            next: 1,
            waiting: 1,
            queued: VecDeque::new(),
            messages: HashMap::new(),
            produced: false,
            started: HashSet::new(),
            changes: HashMap::new(),
            asked: HashMap::new(),
            usage: None,
        }
    }

    fn call(&mut self, method: &str, params: Value) -> String {
        self.next += 1;
        request(self.next, method, params)
    }

    fn open(&mut self) -> String {
        let mut params = json!({
            "cwd": self.cwd,
            "approvalPolicy": policy(self.approval),
            "approvalsReviewer": "user",
            "sandbox": "workspace-write",
        });
        if let Some(model) = &self.model {
            params["model"] = json!(model);
        }
        if !self.add_dirs.is_empty() {
            params["config"] = json!({ "sandbox_workspace_write.writable_roots": self.add_dirs });
        }
        let method = match &self.resume {
            Some(thread) => {
                params["threadId"] = json!(thread);
                "thread/resume"
            }
            None => "thread/start",
        };
        let line = self.call(method, params);
        self.waiting = self.next;
        line
    }

    fn send_turn(&mut self, text: &str) -> String {
        self.produced = false;
        self.usage = None;
        let mut params = json!({
            "threadId": self.thread,
            "input": text_input(text),
            "approvalPolicy": policy(self.approval),
        });
        if let Some(effort) = &self.effort {
            params["effort"] = json!(effort);
        }
        let line = self.call("turn/start", params);
        self.waiting = self.next;
        line
    }

    fn event(&self, make: impl FnOnce(String) -> AntroEvent) -> Output {
        Output::Event(make(self.session_id.clone()))
    }

    fn response(&mut self, message: &Value) -> Vec<Output> {
        // Answers to anything else, such as a mid-turn message, need no action.
        if message["id"].as_u64() != Some(self.waiting) {
            return Vec::new();
        }
        if let Some(error) = message["error"]["message"].as_str() {
            self.queued.clear();
            return vec![Output::TurnEnd {
                error: Some(error.to_owned()),
            }];
        }
        match self.step {
            Step::Initialize => {
                self.step = Step::Open;
                vec![Output::Reply(format!("{INITIALIZED}{}", self.open()))]
            }
            Step::Open => {
                self.step = Step::Ready;
                self.thread = message["result"]["thread"]["id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                let mut out = vec![Output::NativeSession(self.thread.clone())];
                if let Some(text) = self.queued.pop_front() {
                    out.push(Output::Reply(self.send_turn(&text)));
                }
                out
            }
            Step::Ready => Vec::new(),
        }
    }

    fn announce(&mut self, item: &Value) -> Vec<Output> {
        let id = item["id"].as_str().unwrap_or_default().to_owned();
        let Some((name, input)) = tool(item) else {
            return Vec::new();
        };
        if item["type"] == "fileChange" {
            self.changes.insert(id.clone(), item["changes"].clone());
        }
        if !self.started.insert(id.clone()) {
            return Vec::new();
        }
        self.produced = true;
        vec![self.event(|session_id| AntroEvent::ToolStart {
            session_id,
            call_id: id,
            name,
            input,
        })]
    }

    fn completed(&mut self, item: &Value) -> Vec<Output> {
        let id = item["id"].as_str().unwrap_or_default().to_owned();
        if item["type"] == "agentMessage" {
            let streamed = self.messages.remove(&id);
            let content = item["text"]
                .as_str()
                .map(str::to_owned)
                .or(streamed)
                .unwrap_or_default();
            if content.trim().is_empty() {
                return Vec::new();
            }
            self.produced = true;
            return vec![self.event(|session_id| AntroEvent::MessageComplete {
                session_id,
                message_id: id,
                role: Role::Assistant,
                content,
            })];
        }
        if tool(item).is_none() {
            return Vec::new();
        }
        let mut out = self.announce(item);
        let status = match item["status"].as_str() {
            Some("declined") => ToolStatus::Denied,
            Some("failed") => ToolStatus::Error,
            _ => ToolStatus::Ok,
        };
        let output = item["aggregatedOutput"]
            .as_str()
            .or_else(|| item["error"]["message"].as_str())
            .unwrap_or_default()
            .to_owned();
        out.push(self.event(|session_id| AntroEvent::ToolEnd {
            session_id,
            call_id: id,
            status,
            output,
        }));
        out
    }

    fn turn_end(&mut self, turn: &Value) -> Vec<Output> {
        self.turn = None;
        let mut out: Vec<_> = std::mem::take(&mut self.messages)
            .into_iter()
            .map(|(message_id, content)| {
                self.event(|session_id| AntroEvent::MessageComplete {
                    session_id,
                    message_id,
                    role: Role::Assistant,
                    content,
                })
            })
            .collect();
        if let Some((before, now)) = self.usage.take() {
            out.push(self.event(|session_id| AntroEvent::Usage {
                session_id,
                tokens_in: now.0.saturating_sub(before.0),
                tokens_out: now.1.saturating_sub(before.1),
                cost: None,
            }));
        }
        let status = turn["status"].as_str().unwrap_or_default();
        let error = match turn["error"]["message"].as_str() {
            Some(error) => Some(error.to_owned()),
            None if status == "failed" => Some("Codex could not finish the turn".to_owned()),
            None => (status == "completed" && !self.produced)
                .then(|| "Codex finished without any output".to_owned()),
        };
        out.push(Output::TurnEnd { error });
        out
    }

    fn notification(&mut self, method: &str, params: &Value) -> Vec<Output> {
        match method {
            "turn/started" => {
                self.turn = params["turn"]["id"].as_str().map(str::to_owned);
                Vec::new()
            }
            "turn/completed" => self.turn_end(&params["turn"]),
            "item/started" => self.announce(&params["item"]),
            "item/completed" => self.completed(&params["item"]),
            "item/agentMessage/delta" => {
                let message_id = params["itemId"].as_str().unwrap_or("reply").to_owned();
                let text_delta = params["delta"].as_str().unwrap_or_default().to_owned();
                self.messages
                    .entry(message_id.clone())
                    .or_default()
                    .push_str(&text_delta);
                vec![self.event(|session_id| AntroEvent::MessageDelta {
                    session_id,
                    message_id,
                    role: Role::Assistant,
                    text_delta,
                })]
            }
            "thread/tokenUsage/updated" => {
                let read = |from: &Value| -> Tokens {
                    (
                        from["inputTokens"].as_u64().unwrap_or(0),
                        from["outputTokens"].as_u64().unwrap_or(0),
                    )
                };
                let total = read(&params["tokenUsage"]["total"]);
                let last = read(&params["tokenUsage"]["last"]);
                let before = self.usage.map_or_else(
                    || {
                        (
                            total.0.saturating_sub(last.0),
                            total.1.saturating_sub(last.1),
                        )
                    },
                    |(before, _)| before,
                );
                self.usage = Some((before, total));
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn server_request(&mut self, method: &str, message: &Value) -> Vec<Output> {
        let rpc = message["id"].clone();
        let params = &message["params"];
        let reply = |body: Value| vec![Output::Reply(format!("{body}\n"))];
        let (tool, input) = match method {
            "item/commandExecution/requestApproval" => {
                ("shell", json!({ "command": params["command"] }))
            }
            "item/fileChange/requestApproval" => {
                let changes = params["itemId"]
                    .as_str()
                    .and_then(|id| self.changes.get(id))
                    .map(changes_text)
                    .unwrap_or_default();
                ("apply_patch", json!({ "command": changes }))
            }
            // Widening the sandbox is not offered: an empty grant refuses it.
            "item/permissions/requestApproval" => {
                return reply(json!({ "id": rpc, "result": { "permissions": {} } }));
            }
            _ => {
                return reply(json!({ "id": rpc,
                    "error": { "code": -32601, "message": "not supported by this client" } }));
            }
        };
        let item = params["itemId"].as_str().unwrap_or_default();
        // One item can ask again, for example for network access.
        let request_id = match params["approvalId"].as_str() {
            Some(approval) => format!("{item}:{approval}"),
            None => item.to_owned(),
        };
        let mut description = params["reason"].as_str().unwrap_or_default().to_owned();
        if let Some(root) = params["grantRoot"].as_str() {
            description = format!("{description}\nAlso asks to write under {root}");
        }
        if let Some(host) = params["networkApprovalContext"]["host"].as_str() {
            description = format!("{description}\nNetwork access to {host}");
        }
        self.asked.insert(request_id.clone(), rpc);
        vec![self.event(|session_id| AntroEvent::PermissionRequest {
            session_id,
            request_id,
            tool: tool.into(),
            input,
            description: description.trim().to_owned(),
            // Codex's session cache does not say what it covers, so it is not offered.
            session_scope: None,
        })]
    }
}

impl Translator for AppServer {
    fn start(&mut self) -> String {
        initialize(1)
    }

    fn input(&mut self, text: &str) -> String {
        if self.step == Step::Ready {
            return self.send_turn(text);
        }
        self.queued.push_back(text.to_owned());
        String::new()
    }

    fn line(&mut self, line: &str) -> Vec<Output> {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return Vec::new();
        };
        match message["method"].as_str() {
            None => self.response(&message),
            Some(method) if !message["id"].is_null() => self.server_request(method, &message),
            Some(method) => self.notification(method, &message["params"]),
        }
    }

    fn steer(&mut self, text: &str) -> Option<String> {
        let turn = self.turn.clone()?;
        let params = json!({
            "threadId": self.thread,
            "expectedTurnId": turn,
            "input": text_input(text),
        });
        Some(self.call("turn/steer", params))
    }

    /// Takes effect with the next turn; "approve everything" is Antro's own and is immediate.
    fn set_approval(&mut self, approval: Approval) -> Option<String> {
        self.approval = approval;
        None
    }

    fn answer(&mut self, request_id: &str, decision: Decision) -> Option<String> {
        let rpc = self.asked.remove(request_id)?;
        let decision = match decision {
            Decision::Allow | Decision::AllowSession | Decision::AllowAuto => "accept",
            Decision::Reject => "decline",
            Decision::Cancelled => "cancel",
        };
        Some(format!(
            "{}\n",
            json!({ "id": rpc, "result": { "decision": decision } })
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(resume: Option<&str>) -> LaunchConfig {
        LaunchConfig {
            cwd: "/work".into(),
            model: None,
            effort: None,
            approval: Approval::Ask,
            resume: resume.map(str::to_owned),
            add_dirs: Vec::new(),
        }
    }

    /// The fixture is what `scripts/probe/codex-app-server.mjs` received.
    #[test]
    fn replays_two_recorded_turns_with_approvals() {
        let mut codex = AppServer::new("s", &config(None));
        assert!(codex.start().contains("initialize"));
        assert!(codex.input("go").is_empty());
        let mut sent = String::new();
        let mut seen = Vec::new();
        for line in include_str!("../../tests/fixtures/codex/turns.jsonl").lines() {
            for output in codex.line(line) {
                match output {
                    Output::Reply(reply) => sent += &reply,
                    Output::NativeSession(id) => assert!(!id.is_empty()),
                    Output::TurnEnd { error } => seen.push(format!("turn {error:?}")),
                    Output::Event(AntroEvent::PermissionRequest {
                        request_id,
                        tool,
                        input,
                        ..
                    }) => {
                        assert!(!input["command"].as_str().unwrap_or_default().is_empty());
                        let decision = if seen.iter().any(|s| s == "ask shell") {
                            Decision::Allow
                        } else {
                            Decision::Reject
                        };
                        let reply = codex.answer(&request_id, decision).unwrap();
                        assert!(reply.contains("decision"), "{reply}");
                        assert!(codex.answer(&request_id, decision).is_none());
                        seen.push(format!("ask {tool}"));
                    }
                    Output::Event(AntroEvent::ToolEnd { status, .. }) => {
                        seen.push(format!("end {status:?}"));
                    }
                    Output::Event(AntroEvent::Usage { tokens_in, .. }) => assert!(tokens_in > 0),
                    Output::Event(_) => {}
                }
            }
        }
        assert_eq!(
            seen,
            [
                "ask shell",
                "end Denied",
                "turn None",
                "ask apply_patch",
                "end Ok",
                "ask shell",
                "end Ok",
                "turn None"
            ]
        );
        for method in ["initialized", "thread/start", "turn/start"] {
            assert!(sent.contains(method), "{sent}");
        }
    }

    #[test]
    fn resumes_and_reports_a_failed_setup() {
        let mut codex = AppServer::new("s", &config(Some("t9")));
        let out = codex.line(r#"{"id":1,"result":{}}"#);
        assert!(matches!(&out[..], [Output::Reply(r)] if r.contains("thread/resume")));
        let out = codex.line(r#"{"id":2,"error":{"message":"gone"}}"#);
        assert_eq!(
            out,
            [Output::TurnEnd {
                error: Some("gone".into())
            }]
        );
    }

    #[test]
    fn never_lifts_the_sandbox_or_stops_asking_on_its_own() {
        for approval in Approval::ALL {
            let mut codex = AppServer::new(
                "s",
                &LaunchConfig {
                    approval,
                    ..config(None)
                },
            );
            let open = codex.open();
            assert!(open.contains(r#""sandbox":"workspace-write""#), "{open}");
            assert!(!open.contains(r#""never""#), "{open}");
        }
        assert_eq!(parse_version("codex-cli 0.180.0"), Some([0, 180, 0]));
    }

    #[test]
    fn reports_models_and_limits() {
        let models = json!({ "data": [{ "model": "m", "displayName": "M", "isDefault": true,
            "supportedReasoningEfforts": [{ "reasoningEffort": "low" }] }] });
        let limits = json!({ "planType": "plus", "primary":
            { "usedPercent": 10, "windowDurationMins": 300, "resetsAt": 1_798_749_000 } });
        let report = account_report(&models, &limits);
        assert_eq!(report.models[0].id, "default");
        assert_eq!(report.models[1].efforts, ["low"]);
        assert_eq!(report.meters[0].label, "5-hour limit");
        assert!(report.meters[0]
            .resets_at
            .as_ref()
            .unwrap()
            .starts_with("2026-12-31T"));
    }

    /// Reads the signed-in account: `cargo test live_codex -- --ignored`.
    #[test]
    #[ignore = "needs a signed-in Codex"]
    fn live_codex_report() {
        let report = CodexAdapter::default().account().unwrap().unwrap();
        assert!(!report.models.is_empty());
        println!("{} models, {:?}", report.models.len(), report.meters);
    }

    /// A real turn that writes into a second folder: `cargo test live_codex -- --ignored`.
    #[test]
    #[ignore = "needs a signed-in Codex; uses quota"]
    fn live_codex_writes_to_an_added_folder_once_approved() {
        let cwd = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let extra = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let file = extra.path().join("added.txt");
        let config = LaunchConfig {
            cwd: cwd.path().into(),
            add_dirs: vec![extra.path().into()],
            ..config(None)
        };
        let adapter = CodexAdapter::default();
        let mut child = adapter
            .command(&config)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let mut codex = adapter.translator("s", &config);
        stdin.write_all(codex.start().as_bytes()).unwrap();
        codex.input(&format!(
            "Run exactly this shell command: printf ok > {}",
            file.display()
        ));
        let (mut asked, mut steered) = (0, false);
        for line in BufReader::new(child.stdout.take().unwrap()).lines() {
            let mut done = false;
            for output in codex.line(&line.unwrap()) {
                match output {
                    Output::Reply(reply) => stdin.write_all(reply.as_bytes()).unwrap(),
                    Output::Event(AntroEvent::PermissionRequest { request_id, .. }) => {
                        asked += 1;
                        // While it waits, the turn can be told something.
                        if let Some(line) = codex.steer("Then reply with the word heron.") {
                            stdin.write_all(line.as_bytes()).unwrap();
                            steered = true;
                        }
                        let reply = codex.answer(&request_id, Decision::Allow).unwrap();
                        stdin.write_all(reply.as_bytes()).unwrap();
                    }
                    Output::Event(AntroEvent::MessageComplete { content, .. }) => {
                        println!("reply: {content}");
                    }
                    Output::TurnEnd { error } => {
                        assert_eq!(error, None);
                        done = true;
                    }
                    _ => {}
                }
            }
            if done {
                break;
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        assert!(asked >= 1 && steered);
        assert_eq!(std::fs::read_to_string(file).unwrap(), "ok");
    }
}
