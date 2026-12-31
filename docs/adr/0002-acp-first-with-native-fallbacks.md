# ADR 0002 — ACP-first adapters, with native fallbacks

- **Status:** accepted
- **Date:** 2026-12-30

## Context
Agents expose different structured interfaces: Claude Code `stream-json`, Codex `exec --json`,
OpenCode server/SDK, Gemini `stream-json`, Grok streaming-json. Several also speak the **Agent
Client Protocol (ACP)** — an open JSON-RPC/stdio standard (Zed + JetBrains): OpenCode
(`opencode acp`), Gemini/Antigravity (`--acp`/`agy acp`), Grok (agent mode), and official
Claude/Codex adapters. ACP gives sessions, streaming, tool calls, plans and permission requests
through one contract.

## Decision
Implement **one generic ACP v1 client** in the Rust core and use it for every ACP-capable agent.
Where ACP is absent or lags the vendor CLI, fall back to a **per-agent native adapter**
(stream-json / exec --json / server SDK). PTY is a last-resort fallback only. Target ACP **v1**
(stable); do not depend on v2 (preview) yet.

## Consequences
- One protocol covers most agents → less glue, consistent events/approvals.
- Native fallbacks protect us from adapter lag and version drift.
- All adapters normalize to the single `AntroEvent` contract; the UI never sees agent specifics.
- Verified locally: OpenCode 2.7.0 ACP `initialize` + `session/new` succeed (feasibility §2.2).

## Update (2026-12-31): Codex
Codex is driven by its native `codex app-server`, not `codex exec --json`: only the app server
sends permission requests to the client. It is marked experimental, so the adapter pins a minimum
version and is tested against a recorded conversation. Its sign-in may be used by local and
open-source applications only; a commercial or hosted Antro would need another route.
