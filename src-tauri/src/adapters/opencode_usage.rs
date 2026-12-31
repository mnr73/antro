//! Allowance and totals, as OpenCode's own commands report them. No model call is made and no
//! credential is read. The limits endpoint is marked experimental, so anything missing is
//! simply left out.

use std::{
    ffi::OsStr,
    io::Read,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::Value;

use super::{claude_account::severity, Fact, Meter};

const TIMEOUT: Duration = Duration::from_secs(20);

fn run_json(program: &OsStr, args: &[&str]) -> Option<Value> {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(std::env::temp_dir())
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

/// Epoch milliseconds as ISO 8601 UTC (Howard Hinnant's civil-from-days).
fn iso(ms: i64) -> String {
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
    run_json(program, &["api", "GET", "/api/experimental/usage/limits"])
        .map(|limits| go_meters(&limits))
        .unwrap_or_default()
}

/// Everything OpenCode did here, not only through Antro.
pub fn totals(program: &OsStr) -> Option<Fact> {
    let stats = run_json(program, &["stats", "--days", "7", "--cost", "--json"])?;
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
}
