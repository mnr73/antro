//! OpenCode over the Agent Client Protocol: `opencode acp`, JSON-RPC 2.0 on stdio.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    ffi::OsString,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

use serde_json::{json, Value};

use super::{
    opencode_usage, AccountReport, AgentAdapter, Approval, Capabilities, Details, Detection, Fact,
    LaunchConfig, NamedItem, Output, SlashCommand, Translator,
};
use crate::events::{AntroEvent, Decision, Role, ToolStatus};

/// The oldest version this adapter was tried against.
const MIN_VERSION: [u32; 3] = [2, 7, 0];
/// OpenCode runs shell commands and edits without asking unless told otherwise.
const ASK: &str = r#"{"permission":{"edit":"ask","bash":"ask"}}"#;
const TIMEOUT: Duration = Duration::from_secs(30);
const MODELS_PROBED: usize = 60;

pub struct OpenCodeAdapter {
    program: OsString,
}

impl Default for OpenCodeAdapter {
    fn default() -> Self {
        // The installer's folder is often missing from a desktop session's PATH.
        let installed = std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(".opencode/bin/opencode"))
            .filter(|p| p.is_file());
        Self {
            program: installed.map_or_else(|| "opencode".into(), PathBuf::into_os_string),
        }
    }
}

/// Whether the user decides permissions themselves. Their rules then stand untouched, since
/// ours would override theirs and could turn a "deny" into a question.
fn has_own_rules(cwd: &Path, config_home: Option<&Path>) -> bool {
    let mentions = |dir: &Path| {
        ["opencode.json", "opencode.jsonc"].iter().any(|name| {
            std::fs::read_to_string(dir.join(name)).is_ok_and(|s| s.contains("\"permission"))
        })
    };
    config_home.is_some_and(|c| mentions(&c.join("opencode")))
        || cwd
            .ancestors()
            .any(|dir| mentions(dir) || mentions(&dir.join(".opencode")))
}

fn config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

fn parse_version(text: &str) -> Option<[u32; 3]> {
    let word = text.split_whitespace().last()?.trim_start_matches('v');
    let mut parts = word.split('.').map(str::parse);
    Some([
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    ])
}

fn request(id: u64, method: &str, params: Value) -> String {
    format!(
        "{}\n",
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
    )
}

fn initialize(id: u64) -> String {
    // No file system or terminal capabilities: the agent uses its own tools.
    request(
        id,
        "initialize",
        json!({ "protocolVersion": 1, "clientCapabilities": {} }),
    )
}

fn option<'a>(options: &'a Value, id: &str) -> Option<&'a Value> {
    options.as_array()?.iter().find(|o| o["id"] == id)
}

fn values(option: Option<&Value>) -> Vec<&Value> {
    option
        .and_then(|o| o["options"].as_array())
        .map(|list| list.iter().collect())
        .unwrap_or_default()
}

fn efforts(options: &Value) -> Vec<String> {
    values(option(options, "effort"))
        .iter()
        .filter_map(|v| v["value"].as_str())
        .filter(|v| *v != "default")
        .map(str::to_owned)
        .collect()
}

impl AgentAdapter for OpenCodeAdapter {
    fn id(&self) -> &'static str {
        "opencode"
    }

    fn display_name(&self) -> &'static str {
        "OpenCode"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            streaming: true,
            resume: true,
            model_selection: true,
            permissions: true,
            multi_dir: true,
            steering: false,
            accounts: false,
            // It has nothing between asking and not asking.
            approvals: &[Approval::Ask, Approval::All],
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
            // Free models need no sign-in, and reading the CLI's accounts is not our business.
            signed_in: None,
        }
    }

    fn account(&self) -> Option<Result<AccountReport, String>> {
        Some(report(Command::new(&self.program)).map(|mut report| {
            report.meters = opencode_usage::meters(&self.program);
            report.facts.extend(opencode_usage::totals(&self.program));
            report
        }))
    }

    fn command(&self, config: &LaunchConfig) -> Command {
        let mut command = Command::new(&self.program);
        command.arg("acp").current_dir(&config.cwd);
        let set_by_user = ["OPENCODE_CONFIG_CONTENT", "OPENCODE_PERMISSION"]
            .iter()
            .any(|key| std::env::var_os(key).is_some());
        if !set_by_user && !has_own_rules(&config.cwd, config_home().as_deref()) {
            command.env("OPENCODE_CONFIG_CONTENT", ASK);
        }
        command
    }

    fn details(&self, config: &LaunchConfig) -> Option<Result<Details, String>> {
        Some(match &config.resume {
            Some(id) => opencode_usage::details(self.program.as_os_str(), &config.cwd, id),
            None => Ok(Details::default()),
        })
    }

    fn translator(&self, session_id: &str, config: &LaunchConfig) -> Box<dyn Translator> {
        Box::new(Acp::new(session_id, config))
    }
}

/// A short-lived ACP conversation that asks for models and commands, then deletes its session.
struct Probe {
    stdin: std::process::ChildStdin,
    lines: mpsc::Receiver<Value>,
    next: u64,
    commands: Vec<SlashCommand>,
}

impl Probe {
    fn note(&mut self, message: &Value) {
        let update = &message["params"]["update"];
        if update["sessionUpdate"] == "available_commands_update" {
            self.commands = update["availableCommands"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| SlashCommand {
                    name: c["name"].as_str().unwrap_or_default().to_owned(),
                    description: c["description"].as_str().unwrap_or_default().to_owned(),
                    hint: c["input"]["hint"].as_str().unwrap_or_default().to_owned(),
                })
                .collect();
        }
    }

    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next += 1;
        let id = self.next;
        self.stdin
            .write_all(request(id, method, params).as_bytes())
            .map_err(|e| format!("could not reach OpenCode: {e}"))?;
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let mut message = self
                .lines
                .recv_timeout(left)
                .map_err(|_| format!("OpenCode did not answer `{method}`"))?;
            if message["id"] == id && message.get("method").is_none() {
                return match message["error"]["message"].as_str() {
                    Some(error) => Err(error.to_owned()),
                    None => Ok(message["result"].take()),
                };
            }
            self.note(&message);
        }
    }
}

fn report(mut command: Command) -> Result<AccountReport, String> {
    let cwd = std::env::temp_dir();
    let mut child = command
        .arg("acp")
        .current_dir(&cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start OpenCode: {e}"))?;
    let result = ask(&mut child, &cwd);
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn ask(child: &mut std::process::Child, cwd: &Path) -> Result<AccountReport, String> {
    let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        return Err("OpenCode pipes are unavailable".into());
    };
    let (tx, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(message) = serde_json::from_str(&line) {
                if tx.send(message).is_err() {
                    break;
                }
            }
        }
    });
    let mut probe = Probe {
        stdin,
        lines,
        next: 0,
        commands: Vec::new(),
    };
    let hello = probe.call(
        "initialize",
        json!({ "protocolVersion": 1, "clientCapabilities": {} }),
    )?;
    let new = probe.call("session/new", json!({ "cwd": cwd, "mcpServers": [] }))?;
    let session = new["sessionId"].clone();
    let options = &new["configOptions"];
    let current = option(options, "model")
        .and_then(|o| o["currentValue"].as_str())
        .unwrap_or_default()
        .to_owned();
    let default_efforts = efforts(options);

    let mut models = vec![NamedItem {
        id: "default".into(),
        name: "Default".into(),
        description: current.clone(),
        efforts: default_efforts,
    }];
    let listed = values(option(options, "model"));
    for (index, model) in listed.iter().enumerate() {
        let id = model["value"].as_str().unwrap_or_default().to_owned();
        // Effort levels differ by model and are only reported for the selected one.
        let levels = (index < MODELS_PROBED)
            .then(|| {
                probe.call(
                    "session/set_config_option",
                    json!({ "sessionId": session, "configId": "model", "value": id }),
                )
            })
            .and_then(Result::ok)
            .map_or_else(Vec::new, |r| efforts(&r["configOptions"]));
        models.push(NamedItem {
            name: model["name"].as_str().unwrap_or(&id).to_owned(),
            id,
            description: String::new(),
            efforts: levels,
        });
    }
    // Commands arrive on their own shortly after the session opens.
    while let Ok(message) = probe.lines.recv_timeout(Duration::from_millis(300)) {
        probe.note(&message);
    }
    let _ = probe.call("session/delete", json!({ "sessionId": session }));

    Ok(AccountReport {
        facts: vec![
            Fact {
                label: "Default model".into(),
                value: current,
            },
            Fact {
                label: "Version".into(),
                value: hello["agentInfo"]["version"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            },
        ],
        meters: Vec::new(),
        breakdown: Vec::new(),
        models,
        commands: probe.commands,
        bonuses: Vec::new(),
        unrecognised: Vec::new(),
    })
}

/// What the request we are waiting on was for.
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Initialize,
    Open,
    Model,
    Effort,
    Ready,
}

struct Acp {
    session_id: String,
    cwd: PathBuf,
    add_dirs: Vec<PathBuf>,
    model: Option<String>,
    effort: Option<String>,
    resume: Option<String>,
    native: String,
    step: Step,
    next: u64,
    waiting: u64,
    options: Value,
    queued: VecDeque<String>,
    prompt: Option<u64>,
    /// The message being streamed: its id and text so far.
    message: Option<(String, String)>,
    produced: bool,
    started: HashSet<String>,
    rejected: HashSet<String>,
    /// Tool names by call id.
    names: HashMap<String, String>,
    /// Open permission requests by call id: the JSON-RPC id and the offered options.
    asked: HashMap<String, (Value, Value)>,
}

impl Acp {
    /// Where a conversation works, as `session/new` and `session/resume` take it.
    fn location(&self) -> Value {
        let mut params = json!({ "cwd": self.cwd, "mcpServers": [] });
        if !self.add_dirs.is_empty() {
            params["additionalDirectories"] = json!(self.add_dirs);
        }
        params
    }

    fn new(session_id: &str, config: &LaunchConfig) -> Self {
        Self {
            session_id: session_id.into(),
            cwd: config.cwd.clone(),
            add_dirs: config.add_dirs.clone(),
            model: config.model.clone(),
            effort: config.effort.clone(),
            resume: config.resume.clone(),
            native: String::new(),
            step: Step::Initialize,
            next: 1,
            waiting: 1,
            options: Value::Null,
            queued: VecDeque::new(),
            prompt: None,
            message: None,
            produced: false,
            started: HashSet::new(),
            rejected: HashSet::new(),
            names: HashMap::new(),
            asked: HashMap::new(),
        }
    }

    fn call(&mut self, method: &str, params: Value) -> String {
        self.next += 1;
        self.waiting = self.next;
        request(self.next, method, params)
    }

    fn set(&mut self, config: &str, value: &str) -> String {
        let params = json!({ "sessionId": self.native, "configId": config, "value": value });
        self.call("session/set_config_option", params)
    }

    fn send_prompt(&mut self, text: &str) -> String {
        self.produced = false;
        let params = json!({
            "sessionId": self.native,
            "prompt": [{ "type": "text", "text": text }],
        });
        let line = self.call("session/prompt", params);
        self.prompt = Some(self.next);
        line
    }

    /// Takes the next setup step, ending with the first queued prompt.
    fn advance(&mut self) -> Vec<Output> {
        if self.step == Step::Open {
            self.step = Step::Model;
            if let Some(model) = self.model.clone() {
                return vec![Output::Reply(self.set("model", &model))];
            }
        }
        if self.step == Step::Model {
            self.step = Step::Effort;
            // Skipped quietly for a model without that level.
            let offered = values(option(&self.options, "effort"));
            if let Some(effort) = self.effort.clone() {
                if offered.iter().any(|v| v["value"] == effort.as_str()) {
                    return vec![Output::Reply(self.set("effort", &effort))];
                }
            }
        }
        self.step = Step::Ready;
        match self.queued.pop_front() {
            Some(text) => vec![Output::Reply(self.send_prompt(&text))],
            None => Vec::new(),
        }
    }

    fn response(&mut self, message: &Value) -> Vec<Output> {
        let id = message["id"].as_u64();
        let error = message["error"]["message"].as_str().map(str::to_owned);
        if id.is_some() && id == self.prompt {
            self.prompt = None;
            return self.turn_end(&message["result"], error);
        }
        if id != Some(self.waiting) || self.step == Step::Ready {
            return Vec::new();
        }
        if let Some(error) = error {
            self.queued.clear();
            return vec![Output::TurnEnd { error: Some(error) }];
        }
        let result = &message["result"];
        if result["configOptions"].is_array() {
            self.options = result["configOptions"].clone();
        }
        if self.step != Step::Initialize {
            let mut out = Vec::new();
            if self.step == Step::Open && self.native.is_empty() {
                self.native = result["sessionId"].as_str().unwrap_or_default().to_owned();
                out.push(Output::NativeSession(self.native.clone()));
            }
            out.extend(self.advance());
            return out;
        }
        self.step = Step::Open;
        let line = match self.resume.clone() {
            // `resume`, unlike `load`, does not replay the history at us.
            Some(native) => {
                self.native = native.clone();
                let mut params = self.location();
                params["sessionId"] = json!(native);
                self.call("session/resume", params)
            }
            None => {
                let params = self.location();
                self.call("session/new", params)
            }
        };
        vec![Output::Reply(line)]
    }

    fn turn_end(&mut self, result: &Value, error: Option<String>) -> Vec<Output> {
        let mut out = self.flush();
        let usage = &result["usage"];
        let count = |key: &str| usage[key].as_u64().unwrap_or(0);
        if usage.is_object() {
            out.push(Output::Event(AntroEvent::Usage {
                session_id: self.session_id.clone(),
                tokens_in: count("inputTokens") + count("cachedReadTokens"),
                tokens_out: count("outputTokens") + count("thoughtTokens"),
                cost: None,
            }));
        }
        let error = error.or_else(|| {
            let stopped = result["stopReason"].as_str().unwrap_or_default();
            (!self.produced && stopped != "cancelled")
                .then(|| "OpenCode finished without any output".to_owned())
        });
        out.push(Output::TurnEnd { error });
        out
    }

    /// Completes the message being streamed, if any.
    fn flush(&mut self) -> Vec<Output> {
        match self.message.take() {
            Some((message_id, content)) => {
                vec![Output::Event(AntroEvent::MessageComplete {
                    session_id: self.session_id.clone(),
                    message_id,
                    role: Role::Assistant,
                    content,
                })]
            }
            None => Vec::new(),
        }
    }

    /// Announces a tool call once its input is known.
    fn announce(&mut self, call: &Value) -> Vec<Output> {
        let id = call["toolCallId"].as_str().unwrap_or_default().to_owned();
        if !self.started.insert(id.clone()) {
            return Vec::new();
        }
        self.produced = true;
        let name = self
            .names
            .get(&id)
            .cloned()
            .or_else(|| call["name"].as_str().map(str::to_owned))
            .unwrap_or_else(|| call["title"].as_str().unwrap_or("tool").to_owned());
        let mut out = self.flush();
        out.push(Output::Event(AntroEvent::ToolStart {
            session_id: self.session_id.clone(),
            call_id: id,
            name,
            input: call["rawInput"].clone(),
        }));
        out
    }

    fn update(&mut self, update: &Value) -> Vec<Output> {
        let id = update["toolCallId"].as_str().unwrap_or_default().to_owned();
        match update["sessionUpdate"].as_str().unwrap_or_default() {
            "agent_message_chunk" => {
                let message_id = update["messageId"].as_str().unwrap_or("reply").to_owned();
                let text = update["content"]["text"].as_str().unwrap_or_default();
                let mut out = Vec::new();
                if self.message.as_ref().is_some_and(|(m, _)| *m != message_id) {
                    out = self.flush();
                }
                self.message
                    .get_or_insert_with(|| (message_id.clone(), String::new()))
                    .1
                    .push_str(text);
                self.produced |= !text.trim().is_empty();
                out.push(Output::Event(AntroEvent::MessageDelta {
                    session_id: self.session_id.clone(),
                    message_id,
                    role: Role::Assistant,
                    text_delta: text.to_owned(),
                }));
                out
            }
            // The input is still incomplete here; only the tool's name is taken.
            "tool_call" => {
                if let Some(name) = update["title"].as_str() {
                    self.names.insert(id, name.to_owned());
                }
                Vec::new()
            }
            "tool_call_update" => {
                let status = match update["status"].as_str() {
                    Some("in_progress") => return self.announce(update),
                    Some("completed") => ToolStatus::Ok,
                    Some("failed") if self.rejected.contains(&id) => ToolStatus::Denied,
                    Some("failed") => ToolStatus::Error,
                    _ => return Vec::new(),
                };
                let mut out = self.announce(update);
                let output = update["content"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c["content"]["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                out.push(Output::Event(AntroEvent::ToolEnd {
                    session_id: self.session_id.clone(),
                    call_id: id,
                    status,
                    output,
                }));
                out
            }
            _ => Vec::new(),
        }
    }

    fn server_request(&mut self, message: &Value) -> Vec<Output> {
        let rpc = message["id"].clone();
        if message["method"] != "session/request_permission" {
            let refusal = json!({ "jsonrpc": "2.0", "id": rpc,
                "error": { "code": -32601, "message": "not supported by this client" } });
            return vec![Output::Reply(format!("{refusal}\n"))];
        }
        let call = &message["params"]["toolCall"];
        let id = call["toolCallId"].as_str().unwrap_or_default().to_owned();
        let mut out = self.announce(call);
        self.asked
            .insert(id.clone(), (rpc, message["params"]["options"].clone()));
        out.push(Output::Event(AntroEvent::PermissionRequest {
            session_id: self.session_id.clone(),
            request_id: id.clone(),
            tool: self
                .names
                .get(&id)
                .cloned()
                .unwrap_or_else(|| call["name"].as_str().unwrap_or("tool").to_owned()),
            input: call["rawInput"].clone(),
            description: call["title"].as_str().unwrap_or_default().to_owned(),
            // OpenCode's "always" may outlive the session, so it is not offered.
            session_scope: None,
        }));
        out
    }
}

impl Translator for Acp {
    fn start(&mut self) -> String {
        initialize(1)
    }

    fn input(&mut self, text: &str) -> String {
        if self.step == Step::Ready {
            return self.send_prompt(text);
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
            Some(_) if !message["id"].is_null() => self.server_request(&message),
            Some("session/update") => self.update(&message["params"]["update"]),
            Some(_) => Vec::new(),
        }
    }

    fn answer(&mut self, request_id: &str, decision: Decision) -> Option<String> {
        let (rpc, options) = self.asked.remove(request_id)?;
        let kind = match decision {
            Decision::Allow | Decision::AllowSession | Decision::AllowAuto => Some("allow_once"),
            Decision::Reject => Some("reject_once"),
            Decision::Cancelled => None,
        };
        if matches!(decision, Decision::Reject | Decision::Cancelled) {
            self.rejected.insert(request_id.to_owned());
        }
        let chosen = kind.and_then(|kind| {
            options
                .as_array()?
                .iter()
                .find(|o| o["kind"] == kind)?
                .get("optionId")
                .cloned()
        });
        let outcome = match chosen {
            Some(id) => json!({ "outcome": "selected", "optionId": id }),
            None => json!({ "outcome": "cancelled" }),
        };
        let reply = json!({ "jsonrpc": "2.0", "id": rpc, "result": { "outcome": outcome } });
        Some(format!("{reply}\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(resume: Option<&str>) -> LaunchConfig {
        LaunchConfig {
            cwd: "/work".into(),
            model: Some("opencode/deepseek-v4.1-flash-free".into()),
            effort: None,
            approval: Approval::Ask,
            resume: resume.map(str::to_owned),
            add_dirs: Vec::new(),
        }
    }

    #[test]
    fn replays_a_recorded_turn_with_an_approval() {
        let mut acp = Acp::new("s", &config(None));
        assert!(acp.start().contains("initialize"));
        assert!(acp.input("go").is_empty());
        let mut sent = String::new();
        let mut seen = Vec::new();
        for line in include_str!("../../tests/fixtures/opencode/turn.jsonl").lines() {
            for output in acp.line(line) {
                match output {
                    Output::Reply(reply) => sent += &reply,
                    Output::Event(AntroEvent::PermissionRequest {
                        request_id,
                        session_scope,
                        tool,
                        ..
                    }) => {
                        assert_eq!((tool.as_str(), session_scope), ("shell", None));
                        let reply = acp.answer(&request_id, Decision::Allow).unwrap();
                        assert!(reply.contains(r#""optionId":"once""#), "{reply}");
                        seen.push("ask".to_owned());
                    }
                    Output::Event(AntroEvent::ToolStart { input, .. }) => {
                        assert_eq!(input["command"], "echo hi > a.txt");
                        seen.push("start".into());
                    }
                    Output::Event(AntroEvent::ToolEnd { status, .. }) => {
                        assert_eq!(status, ToolStatus::Ok);
                        seen.push("end".into());
                    }
                    Output::Event(AntroEvent::MessageComplete { content, .. }) => {
                        seen.push(content);
                    }
                    Output::Event(AntroEvent::Usage { tokens_in, .. }) => assert!(tokens_in > 0),
                    Output::NativeSession(id) => assert_eq!(id, "ses_1"),
                    Output::TurnEnd { error } => seen.push(format!("turn {error:?}")),
                    Output::Event(_) => {}
                }
            }
        }
        assert_eq!(seen, ["start", "ask", "end", "done", "turn None"]);
        for method in ["session/new", "set_config_option", "session/prompt"] {
            assert!(sent.contains(method), "{sent}");
        }
    }

    #[test]
    fn resumes_and_reports_a_failed_setup() {
        let mut acp = Acp::new("s", &config(Some("ses_9")));
        let out = acp.line(r#"{"id":1,"result":{}}"#);
        assert!(matches!(&out[..], [Output::Reply(r)] if r.contains("session/resume")));
        let out = acp.line(r#"{"id":2,"error":{"message":"gone"}}"#);
        assert_eq!(
            out,
            [Output::TurnEnd {
                error: Some("gone".into())
            }]
        );
    }

    #[test]
    fn leaves_the_users_own_permission_rules_alone() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("a/b");
        std::fs::create_dir_all(&nested).unwrap();
        assert!(!has_own_rules(&nested, None));
        std::fs::write(
            dir.path().join("opencode.json"),
            r#"{"permission":{"bash":"deny"}}"#,
        )
        .unwrap();
        assert!(has_own_rules(&nested, None));
        assert_eq!(parse_version("opencode v2.7.0"), Some([2, 7, 0]));
    }

    /// Runs a real turn on a free model: `cargo test live_opencode -- --ignored`.
    #[test]
    #[ignore = "needs OpenCode and its free models"]
    fn live_opencode_report() {
        let report = OpenCodeAdapter::default().account().unwrap().unwrap();
        assert!(report.models.len() > 1 && !report.commands.is_empty());
        for meter in &report.meters {
            println!(
                "meter {} {}% {:?}",
                meter.label, meter.percent, meter.resets_at
            );
        }
        println!(
            "default {}; {} models, {} commands",
            report.facts[0].value,
            report.models.len(),
            report.commands.len()
        );
    }
}
