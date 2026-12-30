//! One adapter per agent. Nothing outside this module knows an agent's wire format.
//!
//! This covers agents driven as a long-lived process exchanging JSON lines. The generic
//! ACP client (Phase 4) needs a handshake and will widen the trait.

pub mod claude;

use std::{path::PathBuf, process::Command};

use serde::Serialize;

use crate::events::{AntroEvent, Decision};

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
    fn command(&self, config: &LaunchConfig) -> Command;
    /// One user turn, newline terminated.
    fn encode_input(&self, text: &str) -> String;
    fn translator(&self, session_id: &str) -> Box<dyn Translator>;
}
