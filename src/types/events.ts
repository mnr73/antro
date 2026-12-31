/** Hand-mirrored from src-tauri/src/events.rs. */

export type SessionState =
    | "initializing"
    | "idle"
    | "running"
    | "waiting_input"
    | "waiting_approval"
    | "completed"
    | "failed"
    | "stopped";

export type Role = "user" | "assistant";

export type ToolStatus = "running" | "ok" | "error" | "denied" | "stopped";

export type Decision = "allow" | "allow_session" | "allow_auto" | "reject" | "cancelled";

export type LogLevel = "debug" | "info" | "warn" | "error";

export type AntroEvent =
    | {
          type: "session.status";
          session_id: string;
          state: SessionState;
          agent: string;
          model: string | null;
      }
    | {
          type: "message.delta";
          session_id: string;
          message_id: string;
          role: Role;
          text_delta: string;
      }
    | {
          type: "message.complete";
          session_id: string;
          message_id: string;
          role: Role;
          content: string;
      }
    | { type: "tool.start"; session_id: string; call_id: string; name: string; input: unknown }
    | {
          type: "tool.end";
          session_id: string;
          call_id: string;
          status: ToolStatus;
          output: string;
      }
    | {
          type: "permission.request";
          session_id: string;
          request_id: string;
          tool: string;
          input: unknown;
          description: string;
          session_scope: string | null;
      }
    | { type: "permission.resolved"; session_id: string; request_id: string; decision: Decision }
    | {
          type: "usage";
          session_id: string;
          tokens_in: number;
          tokens_out: number;
          cost: number | null;
      }
    | {
          type: "log";
          session_id: string | null;
          level: LogLevel;
          source: string;
          message: string;
      };
