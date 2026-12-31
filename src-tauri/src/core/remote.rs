//! A core on another machine, reached through the user's own `ssh`. Antro opens no port and
//! holds no key: authentication, host checking and configuration are all ssh's.

use std::{process::Stdio, time::Duration};

use tokio::process::Command;

/// Where the install script puts the server binary.
const SERVER: &str = "\"$HOME/.local/bin/antrod\"";
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone)]
pub struct Remote {
    program: Vec<String>,
    destination: String,
}

impl Remote {
    pub fn new(destination: &str) -> Result<Self, String> {
        let destination = destination.trim();
        // A leading dash would be read by ssh as an option.
        if destination.is_empty()
            || destination.starts_with('-')
            || destination.contains(char::is_whitespace)
        {
            return Err(
                "write the server as user@host, an ssh alias, or ssh://user@host:port".into(),
            );
        }
        // Lets a test point at its own ssh configuration.
        let program = std::env::var("ANTRO_SSH").unwrap_or_else(|_| "ssh".into());
        Ok(Self {
            program: program.split_whitespace().map(str::to_owned).collect(),
            destination: destination.to_owned(),
        })
    }

    fn ssh(&self, what: &str) -> Command {
        let mut command = Command::new(&self.program[0]);
        for (name, value) in crate::appimage::host_changes(std::env::vars_os()) {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        command
            .args(&self.program[1..])
            // No terminal to type into: a passphrase comes from the ssh agent or not at all.
            .args(["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10"])
            .args([
                "-o",
                "ServerAliveInterval=15",
                "-o",
                "ServerAliveCountMax=3",
            ])
            .arg("--")
            .arg(&self.destination)
            .arg(format!("exec {SERVER} {what}"))
            .kill_on_drop(true);
        command
    }

    /// The command whose standard streams are the connection to the core.
    pub(crate) fn bridge(&self) -> Command {
        let mut command = self.ssh("bridge");
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        command
    }

    /// Whether the machine answers and has the server installed.
    pub async fn check(&self) -> Result<(), String> {
        let out = tokio::time::timeout(CHECK_TIMEOUT, self.ssh("version").output())
            .await
            .map_err(|_| "the server did not answer in time".to_owned())?
            .map_err(|e| format!("could not run ssh: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        Err(if out.status.code() == Some(127) {
            "connected, but antrod is not installed there".into()
        } else if said.is_empty() {
            "ssh could not connect".into()
        } else {
            said
        })
    }
}
