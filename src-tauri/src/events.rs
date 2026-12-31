//! `AntroEvent`: the single contract between the core and the UI.
//! Mirrored by hand in `src/types/events.ts`; the tests here pin the wire format.

use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

pub const UI_CHANNEL: &str = "antro://event";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Initializing,
    Idle,
    Running,
    WaitingInput,
    WaitingApproval,
    Completed,
    Failed,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolStatus {
    Running,
    Ok,
    Error,
    /// The agent refused to run it for lack of permission.
    Denied,
    /// The session was stopped before it finished.
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Allow,
    /// Allow, and stop asking for the same thing until the agent process ends.
    AllowSession,
    /// Antro allowed it unasked, because the session is set to approve everything.
    AllowAuto,
    Reject,
    /// Nobody decided: the agent withdrew the request or was stopped.
    Cancelled,
}

/// Grows with the adapters; see docs/architecture.md §3 for the full schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum AntroEvent {
    #[serde(rename = "session.status")]
    SessionStatus {
        session_id: String,
        state: SessionState,
        agent: String,
        model: Option<String>,
    },
    #[serde(rename = "message.delta")]
    MessageDelta {
        session_id: String,
        message_id: String,
        role: Role,
        text_delta: String,
    },
    #[serde(rename = "message.complete")]
    MessageComplete {
        session_id: String,
        message_id: String,
        role: Role,
        content: String,
    },
    #[serde(rename = "tool.start")]
    ToolStart {
        session_id: String,
        call_id: String,
        name: String,
        input: serde_json::Value,
    },
    #[serde(rename = "tool.end")]
    ToolEnd {
        session_id: String,
        call_id: String,
        status: ToolStatus,
        output: String,
    },
    #[serde(rename = "permission.request")]
    PermissionRequest {
        session_id: String,
        request_id: String,
        tool: String,
        input: serde_json::Value,
        description: String,
        /// Exactly what "allow for session" would permit; `None` if not offered.
        session_scope: Option<String>,
    },
    #[serde(rename = "permission.resolved")]
    PermissionResolved {
        session_id: String,
        request_id: String,
        decision: Decision,
    },
    #[serde(rename = "usage")]
    Usage {
        session_id: String,
        tokens_in: u64,
        tokens_out: u64,
        cost: Option<f64>,
    },
    #[serde(rename = "log")]
    Log {
        /// `None` for application-level messages.
        session_id: Option<String>,
        level: LogLevel,
        source: String,
        message: String,
    },
}

#[derive(Debug, Clone)]
pub struct EventBus {
    tx: broadcast::Sender<AntroEvent>,
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            tx: broadcast::channel(1024).0,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AntroEvent> {
        self.tx.subscribe()
    }

    pub fn publish(&self, event: AntroEvent) {
        // An error only means nobody is listening.
        let _ = self.tx.send(event);
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn publishes_to_subscribers_with_stable_wire_format() {
        let bus = EventBus::new();
        let mut rx = bus.subscribe();
        bus.publish(AntroEvent::SessionStatus {
            session_id: "s1".into(),
            state: SessionState::WaitingApproval,
            agent: "claude".into(),
            model: None,
        });
        let json = serde_json::to_value(rx.recv().await.unwrap()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "type": "session.status",
                "session_id": "s1",
                "state": "waiting_approval",
                "agent": "claude",
                "model": null,
            })
        );
    }
}
