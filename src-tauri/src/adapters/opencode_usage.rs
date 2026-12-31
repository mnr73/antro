//! Allowance and totals, as OpenCode's own commands report them. No model call is made and no
//! credential is read. The limits endpoint is marked experimental, so anything missing is
//! simply left out.

use std::{
    ffi::OsStr,
    io::Read,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::Value;

use super::{claude_account::severity, Context, Details, Fact, Group, Item, Meter};

const TIMEOUT: Duration = Duration::from_secs(20);

fn run_json(program: &OsStr, dir: &Path, args: &[&str]) -> Option<Value> {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        stdout.read_to_string(&mut text).map(|_| text)
    });
    let deadline = Instant::now() + TIMEOUT;
    while child.try_wait().ok()?.is_none() {
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    serde_json::from_str(&reader.join().ok()?.ok()?).ok()
}

/// One conversation, from OpenCode's own API. Run in the session's folder, which decides the
/// MCP servers it sees.
pub(super) fn details(program: &OsStr, dir: &Path, session: &str) -> Result<Details, String> {
    let get =
        |path: String| run_json(program, dir, &["api", "GET", &path]).map(|mut v| v["data"].take());
    let info = get(format!("/api/session/{session}")).ok_or("OpenCode did not answer")?;
    if info.is_null() {
        return Err("OpenCode has no such conversation".into());
    }
    Ok(parse_details(
        &info,
        &get(format!("/api/session/{session}/context")).unwrap_or_default(),
        &get("/api/model".into()).unwrap_or_default(),
        &get("/api/mcp".into()).unwrap_or_default(),
    ))
}

fn parse_details(info: &Value, context: &Value, models: &Value, mcp: &Value) -> Details {
    let model = &info["model"];
    let described = models
        .as_array()
        .into_iter()
        .flatten()
        .find(|m| m["id"] == model["id"] && m["providerID"] == model["providerID"]);
    // The window holds what the latest answer saw and said.
    let last = context
        .as_array()
        .into_iter()
        .flatten()
        .rfind(|m| m["type"] == "assistant" && m["tokens"].is_object());
    let parts = |tokens: &Value| -> Vec<Item> {
        [
            ("Input", &tokens["input"]),
            ("Cache read", &tokens["cache"]["read"]),
            ("Cache write", &tokens["cache"]["write"]),
            ("Output", &tokens["output"]),
            ("Reasoning", &tokens["reasoning"]),
        ]
        .into_iter()
        .filter_map(|(name, v)| {
            let tokens = v.as_u64().filter(|n| *n > 0)?;
            Some(Item {
                name: name.into(),
                note: None,
                tokens: Some(tokens),
            })
        })
        .collect()
    };
    let context = last
        .zip(described.and_then(|m| m["limit"]["context"].as_u64()))
        .map(|(message, max)| {
            let parts = parts(&message["tokens"]);
            Context {
                used: parts.iter().filter_map(|p| p.tokens).sum(),
                max,
                parts,
            }
        });

    let mut facts = Vec::new();
    let mut fact = |label: &str, value: String| {
        facts.push(Fact {
            label: label.into(),
            value,
        });
    };
    if let (Some(provider), Some(id)) = (model["providerID"].as_str(), model["id"].as_str()) {
        fact("Context model", format!("{provider}/{id}"));
    }
    if let Some(cost) = info["cost"].as_f64() {
        fact("Cost so far", format!("${cost:.4}"));
    }
    if let Some(limit) = described.and_then(|m| m["limit"]["output"].as_u64()) {
        fact("Longest answer", format!("{limit} tokens"));
    }

    let mut groups = Vec::new();
    let total = parts(&info["tokens"]);
    if !total.is_empty() {
        groups.push(Group {
            title: "Tokens over the whole conversation".into(),
            items: total,
        });
    }
    let servers: Vec<Item> = mcp
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            Some(Item {
                name: s["name"].as_str()?.into(),
                note: s["status"]["status"]
                    .as_str()
                    .or(s["status"].as_str())
                    .map(str::to_owned),
                tokens: None,
            })
        })
        .collect();
    if !servers.is_empty() {
        groups.push(Group {
            title: "MCP servers".into(),
            items: servers,
        });
    }
    Details {
        context,
        facts,
        groups,
    }
}

/// Epoch milliseconds as ISO 8601 UTC (Howard Hinnant's civil-from-days).
pub(super) fn iso(ms: i64) -> String {
    let seconds = ms.div_euclid(1000);
    let days = seconds.div_euclid(86_400) + 719_468;
    let time = seconds.rem_euclid(86_400);
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        time / 3600,
        time / 60 % 60,
        time % 60
    )
}

/// The Go plan's windows. The workspace name, often an email address, is not taken.
fn go_meters(limits: &Value) -> Vec<Meter> {
    [
        ("rolling", "Go, current window"),
        ("weekly", "Go, this week"),
        ("monthly", "Go, this month"),
    ]
    .into_iter()
    .filter_map(|(key, label)| {
        let window = &limits["data"]["go"][key];
        let percent = window["percent"].as_f64()?;
        Some(Meter {
            label: label.into(),
            percent,
            resets_at: window["resetsAt"].as_i64().map(iso),
            severity: if window["limited"] == true {
                "critical".into()
            } else {
                severity(percent)
            },
        })
    })
    .collect()
}

pub fn meters(program: &OsStr) -> Vec<Meter> {
    run_json(
        program,
        &std::env::temp_dir(),
        &["api", "GET", "/api/experimental/usage/limits"],
    )
    .map(|limits| go_meters(&limits))
    .unwrap_or_default()
}

/// Everything OpenCode did here, not only through Antro.
pub fn totals(program: &OsStr) -> Option<Fact> {
    let stats = run_json(
        program,
        &std::env::temp_dir(),
        &["stats", "--days", "7", "--cost", "--json"],
    )?;
    let tokens = &stats["tokens"];
    let million = |v: &Value| v.as_u64().unwrap_or(0) as f64 / 1e6;
    Some(Fact {
        label: "Last 7 days, all OpenCode".into(),
        value: format!(
            "{:.1}M input, {:.1}M cached, {:.1}M output tokens",
            million(&tokens["input"]),
            million(&tokens["cache"]["read"]),
            million(&tokens["output"]),
        ),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_go_windows_and_ignores_a_signed_out_answer() {
        let meters = go_meters(&json!({ "data": { "go": {
            "rolling": { "percent": 0, "limited": false, "resetsAt": 1_798_727_955_840_i64 },
            "weekly": { "percent": 100, "limited": true, "resetsAt": 1_799_020_800_000_i64 },
        } } }));
        assert_eq!(meters.len(), 2);
        assert_eq!(meters[1].severity, "critical");
        assert_eq!(meters[1].resets_at.as_deref(), Some("2027-01-04T00:00:00Z"));
        assert!(go_meters(&json!({ "data": null })).is_empty());
    }

    #[test]
    fn context_is_what_the_latest_answer_held() {
        let info = json!({ "model": { "id": "m", "providerID": "p" }, "cost": 0.5,
            "tokens": { "input": 900, "output": 90 } });
        let context = json!([
            { "type": "assistant", "tokens": { "input": 1, "output": 1 } },
            { "type": "assistant", "tokens": { "input": 10, "output": 5, "cache": { "read": 25 } } },
            { "type": "idle" },
        ]);
        let models = json!([{ "id": "m", "providerID": "p", "limit": { "context": 200 } }]);
        let details = parse_details(&info, &context, &models, &Value::Null);
        let held = details.context.unwrap();
        assert_eq!((held.used, held.max), (40, 200));
        assert_eq!(details.groups[0].items.len(), 2);
    }
}
