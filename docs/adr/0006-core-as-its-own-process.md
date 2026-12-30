# ADR 0006: the core runs as its own process

Date: 2026-12-30. Status: accepted.

## Context
Agents died with the window: closing Antro, or `tauri dev` rebuilding it after an agent edited
Antro's own code, stopped work in progress.

## Decision
The same binary runs as `antro --core <data dir>`, owning SQLite, the adapters and every agent
process. The window is a client over `core.sock` (mode 0600) in the data folder, speaking JSON
lines. The window starts a core when none answers, detached through a short-lived launcher.

- One core per data folder (`core.lock`).
- It exits after ten minutes with no window and no running turn.
- A window from a newer build asks an older core to retire; the core does so once no turn is
  running or waiting for approval.
- Permission requests still go to the UI: with no window open the agent waits.

## Consequences
- Frontend changes apply at once; core changes apply when the agents are idle.
- "Close the window" no longer means "stop everything"; Settings has a button for that.
- Unix only for now. Windows needs a named-pipe transport before Phase 8 packaging.
