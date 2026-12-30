//! Spawns agents in their own process group and takes the whole tree down with them.

use std::{process::Stdio, time::Duration};

use tokio::process::{Child, Command};

const GRACE: Duration = Duration::from_secs(3);

pub fn spawn(command: std::process::Command) -> std::io::Result<Child> {
    let mut command = Command::from(command);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    command.process_group(0);
    command.spawn()
}

/// Every descendant of `root`, including ones that moved to their own process group
/// (agents often start shell commands that way). Must be read while `root` is alive.
#[cfg(target_os = "linux")]
fn descendants(root: i32) -> Vec<i32> {
    let parents: Vec<(i32, i32)> = std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let pid: i32 = entry.ok()?.file_name().to_str()?.parse().ok()?;
            let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
            // The command name may contain spaces; fields resume after the last ')'.
            let ppid = stat.rsplit_once(')')?.1.split_whitespace().nth(1)?;
            Some((pid, ppid.parse().ok()?))
        })
        .collect();
    let mut found = vec![root];
    let mut next = 0;
    while next < found.len() {
        let parent = found[next];
        found.extend(
            parents
                .iter()
                .filter(|(_, p)| *p == parent)
                .map(|(c, _)| *c),
        );
        next += 1;
    }
    found.split_off(1)
}

#[cfg(all(unix, not(target_os = "linux")))]
fn descendants(_root: i32) -> Vec<i32> {
    Vec::new()
}

#[cfg(unix)]
fn signal(pid: i32, signal: i32) {
    // SAFETY: kill(2) has no memory preconditions; a stale pid only yields ESRCH.
    unsafe {
        libc::kill(pid, signal);
    }
}

/// Asks politely, then kills the process group and any stragglers.
pub async fn kill_tree(child: &mut Child) {
    #[cfg(unix)]
    if let Some(pid) = child.id().and_then(|id| i32::try_from(id).ok()) {
        let mut tree = descendants(pid);
        signal(-pid, libc::SIGTERM);
        tree.iter().for_each(|&p| signal(p, libc::SIGTERM));
        let _ = tokio::time::timeout(GRACE, child.wait()).await;
        tree.extend(descendants(pid));
        signal(-pid, libc::SIGKILL);
        tree.iter().for_each(|&p| signal(p, libc::SIGKILL));
    }
    let _ = child.kill().await;
}

/// Removes whatever an already-exited agent left running in its group.
pub fn reap_group(pid: Option<u32>) {
    #[cfg(unix)]
    if let Some(pid) = pid.and_then(|id| i32::try_from(id).ok()) {
        signal(-pid, libc::SIGKILL);
    }
    #[cfg(not(unix))]
    let _ = pid;
}
