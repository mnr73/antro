//! One adapter per agent. Nothing outside this module knows an agent's wire format.
//!
//! This covers agents driven as a long-lived process exchanging JSON lines. The generic
//! ACP client (Phase 4) needs a handshake and will widen the trait.

pub mod claude;
mod claude_account;
mod claude_history;
pub mod opencode;

use std::{path::PathBuf, process::Command};

use serde::Serialize;

use crate::{
    events::{AntroEvent, Decision},
    transcript::Entry,
};

/// A conversation started in the agent's own terminal UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSession {
    pub native_id: String,
    pub title: String,
    pub cwd: String,
    pub updated_at: i64,
}

#[derive(Debug, Default)]
pub struct History {
    pub entries: Vec<Entry>,
    /// Identifies the latest message written outside Antro.
    pub terminal_mark: Option<String>,
}

/// What the UI may offer for this agent.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub streaming: bool,
    pub resume: bool,
    pub model_selection: bool,
    /// Antro can answer the agent's permission prompts.
    pub permissions: bool,
    pub multi_dir: bool,
    /// Has an account report (plan limits, models, commands).
    pub account: bool,
}

/// An agent's account as it describes it. Generic on purpose: each adapter fills in
/// what its CLI offers and the UI renders it without knowing which agent it is.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountReport {
    pub facts: Vec<Fact>,
    /// Plan limits.
    pub meters: Vec<Meter>,
    /// What the usage consisted of.
    pub breakdown: Vec<Meter>,
    pub models: Vec<NamedItem>,
    pub commands: Vec<SlashCommand>,
    /// Extra allowance on offer, only as far as the CLI itself says so.
    pub bonuses: Vec<String>,
    /// Data the CLI sent that the adapter does not understand yet.
    pub unrecognised: Vec<Fact>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fact {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meter {
    pub label: String,
    pub percent: f64,
    /// RFC 3339, as received.
    pub resets_at: Option<String>,
    /// `normal`, `warning` or `critical`.
    pub severity: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NamedItem {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Reasoning effort levels a model accepts, lowest first.
    pub efforts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SlashCommand {
    pub name: String,
    pub description: String,
    pub hint: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    pub installed: bool,
    pub version: Option<String>,
    /// Installed and at least the pinned minimum version.
    pub supported: bool,
    /// `None` when it could not be determined.
    pub signed_in: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct LaunchConfig {
    pub cwd: PathBuf,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub resume: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Output {
    Event(AntroEvent),
    /// The agent's own id for this conversation, needed to resume it.
    NativeSession(String),
    TurnEnd {
        error: Option<String>,
    },
    /// Something the protocol requires us to send straight back.
    Reply(String),
}

/// Stateful decoder for one agent process.
pub trait Translator: Send {
    /// What to write as soon as the process is up.
    fn start(&mut self) -> String {
        String::new()
    }
    /// Encodes one user turn, newline terminated. Empty if it has to wait for the agent;
    /// it then goes out as a [`Output::Reply`].
    fn input(&mut self, text: &str) -> String;
    fn line(&mut self, line: &str) -> Vec<Output>;
    /// Encodes the user's answer. `None` if that request is no longer open.
    fn answer(&mut self, request_id: &str, decision: Decision) -> Option<String>;
}

pub trait AgentAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn capabilities(&self) -> Capabilities;
    /// Blocking: runs the CLI.
    fn detect(&self) -> Detection;
    /// Blocking. `None` if the agent has nothing to report. Must not start a model turn.
    fn account(&self) -> Option<Result<AccountReport, String>> {
        None
    }
    /// Blocking.
    fn terminal_sessions(&self) -> Vec<TerminalSession> {
        Vec::new()
    }
    /// Cheap. Changes whenever the history might have.
    fn history_stamp(&self, _native_id: &str) -> Option<i64> {
        None
    }
    /// Blocking. The agent's own record of a conversation, if Antro can read it.
    fn history(&self, _native_id: &str) -> Option<History> {
        None
    }
    fn command(&self, config: &LaunchConfig) -> Command;
    fn translator(&self, session_id: &str, config: &LaunchConfig) -> Box<dyn Translator>;
}
