//! Claude Code's account data, asked for over the control protocol. No prompt is sent,
//! so nothing is spent, and the CLI does its own authentication (ADR 0003).

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

use serde_json::{json, Value};

use super::{AccountReport, Context, Details, Fact, Group, Item, Meter, NamedItem, SlashCommand};

const TIMEOUT: Duration = Duration::from_secs(30);
const REQUESTS: [&str; 2] = ["initialize", "get_usage"];

/// Keys of `rate_limits` that are either shown or deliberately ignored.
const KNOWN_LIMITS: [&str; 9] = [
    "five_hour",
    "seven_day",
    "extra_usage",
    "limits",
    "meter",
    "spend",
    "member_dashboard_available",
    "seven_day_breakdown",
    "model_scoped",
];

/// `command` must already point at the CLI.
pub fn fetch(mut command: Command) -> Result<AccountReport, String> {
    command
        // Neutral folder and no settings: no project's hooks should run for this.
        .current_dir(std::env::temp_dir())
        .args([
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--strict-mcp-config",
            "--setting-sources",
            "",
            "--no-session-persistence",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|e| format!("could not start the CLI: {e}"))?;
    let answers = ask(&mut child, &REQUESTS);
    let _ = child.kill();
    let _ = child.wait();
    let answers = answers?;
    let initialize = answers.get("initialize").ok_or("the CLI did not answer")?;
    Ok(parse(initialize, answers.get("get_usage")))
}

fn ask(
    child: &mut std::process::Child,
    requests: &[&str],
) -> Result<HashMap<String, Value>, String> {
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    let stdout = child.stdout.take().ok_or("no stdout")?;
    for subtype in requests {
        let request = json!({
            "type": "control_request",
            "request_id": subtype,
            "request": { "subtype": subtype },
        });
        writeln!(stdin, "{request}").map_err(|e| e.to_string())?;
    }
    let (tx, rx) = mpsc::channel();
    // Ends when the pipe closes, which killing the child guarantees.
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + TIMEOUT;
    let mut answers = HashMap::new();
    let mut seen = 0;
    while seen < requests.len() {
        let wait = deadline.saturating_duration_since(Instant::now());
        let Ok(line) = rx.recv_timeout(wait) else {
            break;
        };
        let Ok(event) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if event["type"] != "control_response" {
            continue;
        }
        seen += 1;
        let response = &event["response"];
        if response["subtype"] == "success" {
            if let Some(id) = response["request_id"].as_str() {
                answers.insert(id.to_owned(), response["response"].clone());
            }
        }
    }
    Ok(answers)
}

/// `command` must be the one a turn of the session would run, so that the same memory files,
/// skills and servers are loaded. Nothing is written to the conversation.
pub fn details(mut command: Command) -> Result<Details, String> {
    command
        .arg("--no-session-persistence")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|e| format!("could not start the CLI: {e}"))?;
    let answers = ask(
        &mut child,
        &["initialize", "get_context_usage", "mcp_status"],
    );
    let _ = child.kill();
    let _ = child.wait();
    let answers = answers?;
    if !answers.contains_key("initialize") {
        return Err("the CLI did not answer".into());
    }
    Ok(parse_details(&answers))
}

fn item(name: impl Into<String>, note: Option<String>, tokens: Option<u64>) -> Item {
    Item {
        name: name.into(),
        note,
        tokens,
    }
}

/// The rows of `list`, named by the first key present.
fn rows(list: &Value, names: &[&str], note: &str) -> Vec<Item> {
    let Some(list) = list.as_array() else {
        return Vec::new();
    };
    let mut rows: Vec<Item> = list
        .iter()
        .filter_map(|row| {
            let name = names.iter().find_map(|k| row[*k].as_str())?;
            let note = row[note].as_str().map(str::to_owned);
            Some(item(name, note, row["tokens"].as_u64()))
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.tokens));
    rows
}

fn parse_details(answers: &HashMap<String, Value>) -> Details {
    let null = Value::Null;
    let get = |id: &str| answers.get(id).unwrap_or(&null);
    let (initialize, usage) = (get("initialize"), get("get_context_usage"));
    let context = usage["totalTokens"]
        .as_u64()
        .zip(usage["maxTokens"].as_u64())
        .map(|(used, max)| Context {
            used,
            max,
            parts: usage["categories"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| {
                    let kind = c["kind"].as_str().filter(|k| *k != "used");
                    let name = c["name"].as_str()?;
                    Some(item(name, kind.map(str::to_owned), c["tokens"].as_u64()))
                })
                .collect(),
        });

    let account = &initialize["account"];
    let mut facts = Vec::new();
    for (label, value) in [
        ("Context model", &usage["model"]),
        ("CLI version", &initialize["claude_code_version"]),
        ("Output style", &initialize["output_style"]),
        ("Plan", &account["subscriptionType"]),
        ("Signed in as", &account["email"]),
        ("Organisation", &account["organization"]),
    ] {
        if let Some(value) = value.as_str().filter(|v| !v.is_empty()) {
            facts.push(fact(label, value));
        }
    }
    if let Some(at) = usage["autoCompactThreshold"].as_u64() {
        facts.push(fact("Compacts itself at", format!("{at} tokens")));
    }

    let mcp = get("mcp_status");
    let mut servers = rows(&mcp["mcpServers"], &["name"], "status");
    if mcp["connectorsPending"] == true {
        servers.push(item("Connectors", Some("still connecting".into()), None));
    }
    let groups = [
        ("MCP servers", servers),
        (
            "MCP tools",
            rows(&usage["mcpTools"], &["name"], "serverName"),
        ),
        (
            "Memory files",
            rows(&usage["memoryFiles"], &["path"], "type"),
        ),
        (
            "Skills",
            rows(&usage["skills"]["skillFrontmatter"], &["name"], "source"),
        ),
        (
            "Custom agents",
            rows(&usage["agents"], &["agentType", "name"], "source"),
        ),
    ]
    .into_iter()
    .filter(|(_, items)| !items.is_empty())
    .map(|(title, items)| Group {
        title: title.into(),
        items,
    })
    .collect();
    Details {
        context,
        facts,
        groups,
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn fact(label: &str, value: impl Into<String>) -> Fact {
    Fact {
        label: label.into(),
        value: value.into(),
    }
}

pub(super) fn severity(percent: f64) -> String {
    match percent {
        p if p >= 90.0 => "critical",
        p if p >= 75.0 => "warning",
        _ => "normal",
    }
    .into()
}

fn meter(label: impl Into<String>, percent: f64, item: &Value) -> Meter {
    Meter {
        label: label.into(),
        percent,
        resets_at: item["resets_at"].as_str().map(str::to_owned),
        severity: item["severity"]
            .as_str()
            .map_or_else(|| severity(percent), str::to_owned),
    }
}

fn limit_label(limit: &Value) -> String {
    let base = match limit["kind"].as_str().unwrap_or_default() {
        "session" => "Current session (5 hours)".to_owned(),
        "weekly_all" => "This week, all models".to_owned(),
        other => other.replace('_', " "),
    };
    match &limit["scope"] {
        Value::Null => base,
        Value::String(scope) => format!("{base} · {scope}"),
        scope => match scope["model"]["display_name"].as_str() {
            Some(model) => format!("{base} · {model}"),
            None => format!("{base} · {scope}"),
        },
    }
}

fn parse(initialize: &Value, usage: Option<&Value>) -> AccountReport {
    let mut report = AccountReport::default();
    let account = &initialize["account"];
    for (label, key) in [
        ("Signed in as", "email"),
        ("Organisation", "organization"),
        ("Plan", "subscriptionType"),
        ("API provider", "apiProvider"),
    ] {
        if let Some(value) = account[key].as_str() {
            report.facts.push(fact(label, value));
        }
    }
    report.models = initialize["models"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| NamedItem {
            id: text(&m["value"]),
            name: text(&m["displayName"]),
            description: text(&m["description"]),
            efforts: m["supportedEffortLevels"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|level| level.as_str().map(str::to_owned))
                .collect(),
        })
        .collect();
    report.commands = initialize["commands"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| SlashCommand {
            name: text(&c["name"]),
            description: text(&c["description"]),
            hint: text(&c["argumentHint"]),
        })
        // Internal plumbing is prefixed with underscores.
        .filter(|c| !c.name.is_empty() && !c.name.starts_with('_'))
        .collect();

    let Some(limits) = usage.map(|u| &u["rate_limits"]) else {
        return report;
    };
    match limits["limits"].as_array() {
        Some(list) => {
            report.meters = list
                .iter()
                .filter_map(|l| Some(meter(limit_label(l), l["percent"].as_f64()?, l)))
                .collect();
        }
        None => {
            for (key, label) in [
                ("five_hour", "Current session (5 hours)"),
                ("seven_day", "This week"),
            ] {
                if let Some(percent) = limits[key]["utilization"].as_f64() {
                    report.meters.push(meter(label, percent, &limits[key]));
                }
            }
        }
    }
    report.breakdown = limits["seven_day_breakdown"]["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            Some(Meter {
                label: text(&r["display_name"]),
                percent: r["percent"].as_f64()?,
                resets_at: None,
                severity: "normal".into(),
            })
        })
        .collect();
    if let Some(enabled) = limits["extra_usage"]["is_enabled"].as_bool() {
        report.facts.push(fact(
            "Extra usage credits",
            if enabled { "On" } else { "Off" },
        ));
    }
    // Grants and promotions appear under keys that are null until they apply. Show
    // them raw rather than guess at their meaning.
    if let Some(map) = limits.as_object() {
        report.unrecognised = map
            .iter()
            .filter(|(k, v)| !v.is_null() && !KNOWN_LIMITS.contains(&k.as_str()))
            .map(|(k, v)| fact(k, v.to_string()))
            .collect();
        // The meaning of these fields is undocumented, so only their names are reported.
        report.bonuses = report
            .unrecognised
            .iter()
            .map(|f| f.label.as_str())
            .filter(|key| key.contains("promo") || key.contains("offer"))
            .map(|key| key.replace('_', " "))
            .collect();
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../tests/fixtures/claude/account.json");

    #[test]
    fn recorded_answers_become_a_report() {
        let data: Value = serde_json::from_str(FIXTURE).unwrap();
        let report = parse(&data["initialize"], Some(&data["get_usage"]));
        let labels: Vec<_> = report.meters.iter().map(|m| m.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Current session (5 hours)", "This week, all models"]
        );
        assert_eq!(report.meters[1].severity, "critical");
        assert!(report.meters[1].resets_at.is_some());
        assert!(report.commands.iter().any(|c| c.name == "usage"));
        assert!(!report.commands.iter().any(|c| c.name.starts_with('_')));
        assert!(!report.models.is_empty());
        assert!(report.unrecognised.is_empty());
    }

    #[test]
    fn unknown_grants_are_surfaced_and_missing_usage_is_fine() {
        let usage = json!({ "rate_limits": {
            "five_hour": { "utilization": 80 },
            "promo_credits": { "amount": 1 },
        }});
        let report = parse(&json!({}), Some(&usage));
        assert_eq!(report.meters[0].severity, "warning");
        assert_eq!(report.unrecognised[0].label, "promo_credits");
        assert_eq!(report.bonuses, ["promo credits"]);
        assert_eq!(parse(&json!({}), None), AccountReport::default());
    }

    /// Needs a signed-in CLI but sends no prompt: `cargo test live_account -- --ignored`.
    #[test]
    #[ignore = "needs a signed-in Claude Code"]
    fn live_account() {
        use crate::adapters::{claude::ClaudeCodeAdapter, AgentAdapter};
        let report = ClaudeCodeAdapter::default().account().unwrap().unwrap();
        assert!(!report.meters.is_empty());
        assert!(!report.models.is_empty());
        assert!(!report.commands.is_empty());
        let names: Vec<_> = report.unrecognised.iter().map(|f| &f.label).collect();
        println!("unrecognised: {names:?}");
    }

    #[test]
    fn context_details_are_read_from_the_control_answers() {
        let answers = HashMap::from([
            (
                "initialize".to_owned(),
                json!({ "account": { "subscriptionType": "Pro" } }),
            ),
            (
                "get_context_usage".to_owned(),
                json!({
                    "totalTokens": 60, "maxTokens": 100,
                    "categories": [
                        { "name": "Messages", "tokens": 50, "kind": "used" },
                        { "name": "Free space", "tokens": 40, "kind": "free" },
                    ],
                    "memoryFiles": [{ "path": "/a/CLAUDE.md", "type": "Project", "tokens": 7 }],
                }),
            ),
        ]);
        let details = parse_details(&answers);
        let context = details.context.unwrap();
        assert_eq!((context.used, context.max), (60, 100));
        assert_eq!(context.parts[0].note, None);
        assert_eq!(context.parts[1].note.as_deref(), Some("free"));
        assert_eq!(details.facts, [fact("Plan", "Pro")]);
        assert_eq!(details.groups.len(), 1);
        assert_eq!(details.groups[0].items[0].name, "/a/CLAUDE.md");
    }
}
