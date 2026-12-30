# ADR 0003 — Auth is owned by the CLI; Antro never touches tokens

- **Status:** accepted
- **Date:** 2026-12-30

## Context
The user explicitly does not want OAuth-based login in Antro (it has caused problems). Subscription
OAuth tokens are sensitive and reusing/proxying them breaches provider terms. Each official CLI
already implements its own login and credential storage.

## Decision
- Antro **never** implements OAuth, never reads/copies/refreshes/reuses subscription tokens, and
  never proxies subscription credentials as an API gateway.
- Each agent signs in through its **own official flow** (`claude login`, `opencode auth login`,
  `codex login`, `gemini`/`agy` login, `grok login`). Antro only **detects** auth status and, when
  missing, opens the official login in a terminal (PTY) panel.
- Plain API providers use API keys stored in the **OS credential store**, referenced from SQLite,
  never exposed to the frontend.
- No credential sharing/rotation, no rate-limit circumvention, no impersonation of official clients.

## Consequences
- Compliance-safe and simpler: no token lifecycle in Antro.
- Evidence: OpenCode ACP `initialize` returns `authMethods` = "run `opencode auth login`";
  Claude `init` reports `apiKeySource` without exposing tokens (feasibility §2, §4).
- UX must make "sign in with the official CLI" a clear, one-click action.
