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
          type: "log";
          session_id: string | null;
          level: LogLevel;
          source: string;
          message: string;
      };
