# Antro

**A unified desktop workspace for AI coding agents — chat-first, not terminal-first.**

Antro is a cross-platform desktop app (Linux first) that manages, orchestrates and talks to
multiple AI coding agents through one graphical interface. It is the GUI answer to terminal
agent multiplexers like [herdr](https://herdr.dev): same idea — many agents, one place, states
you can glance at, work that survives detach — but the primary interaction is a **chat UI**,
not a terminal, and the agents are driven through their **official structured interfaces**
instead of screen-scraping.

## The two non-negotiable principles

1. **Native engines, unified experience.** Antro does not reinvent agent loops, tool execution,
   context management or auth. It runs the official CLIs/SDKs (Claude Code, OpenCode, Codex,
   Gemini/Antigravity, Grok Build, …) as execution engines and builds one consistent UX around
   them. See [ADR 0001](docs/adr/0001-native-cli-engines.md).
2. **Login stays with the CLI.** No OAuth reimplementation, no extracting/copying/reusing
   subscription tokens, no proxying subscription credentials as an API gateway. Each agent
   signs in through its own official flow (`claude login`, `opencode auth login`, `codex login`,
   `gemini`/`agy` login, `grok login`); Antro only detects auth status and opens the official
   login when needed. API keys for plain API providers live in the OS credential store.
   See [ADR 0003](docs/adr/0003-auth-owned-by-cli.md) and [feasibility §4](docs/feasibility.md).

## What it looks like

The locked visual direction is **Orbit** — a dark, calm console: slim icon rail, search-first
top bar, one large rounded panel, thin dividers instead of card soup, a distinct colour per
agent, coral reserved for warnings/approvals.

- Design reference (offline, self-contained): [`docs/design/orbit-workspace-tabs.html`](docs/design/orbit-workspace-tabs.html)
- Screenshots: [`docs/design/screenshots/`](docs/design/screenshots/)
- Tokens & rules: [`docs/design/design-system.md`](docs/design/design-system.md)

Screens: Dashboard, and the session workspace tabs **Chat · Changes · Files · Terminal · Logs · Git**.
The UI is **English-only**; the chat itself is bidi-correct (Persian/Arabic + English mixed,
code/paths always LTR). See [ADR 0005](docs/adr/0005-english-ui-bidi-chat.md).

Sessions can span **multiple repositories** (project repo + linked repos). Changes and Git
aggregate every repo the session touched; commits are created per repository.
See [ADR 0004](docs/adr/0004-multi-repo-sessions.md).

## Stack

Tauri 2 · Rust core · Vue 3 + TypeScript · Tailwind CSS · shadcn-vue · Pinia · SQLite ·
PTY (portable-pty) · Monaco/CodeMirror for code & diff · xterm.js for the optional terminal ·
SSH for remote machines (later phase).

## Status

**Phase 2 — first agent.** Claude Code sessions run in the chat with streaming, tool cards,
stop and resume. Approvals are Phase 3: until then, actions that need permission are denied.
Exit gates still open are listed in the [roadmap](docs/roadmap.md).

- Feasibility (incl. live probes of Claude Code 2.1.358 and OpenCode 2.7.0 on this machine):
  [`docs/feasibility.md`](docs/feasibility.md)
- Product requirements: [`docs/prd.md`](docs/prd.md) (derived from the
  [AgentDesk spec](docs/reference/agentdesk-spec.md))
- Architecture: [`docs/architecture.md`](docs/architecture.md)
- Phased plan with exit gates: [`docs/roadmap.md`](docs/roadmap.md)
- Decisions: [`docs/adr/`](docs/adr/)
- Probe scripts: [`scripts/probe/`](scripts/probe/)

## Quick start

```bash
pnpm install
pnpm tauri dev      # Linux: needs webkit2gtk-4.1, libdbus-1-dev, Rust 1.94+
pnpm typecheck && pnpm lint && pnpm test
cargo test --manifest-path src-tauri/Cargo.toml
```

## Working on this repo

Read [`AGENTS.md`](AGENTS.md) first. Work is phase-gated; each phase has explicit exit
criteria in [`docs/roadmap.md`](docs/roadmap.md). Never bypass agent permission mechanisms,
never touch agent credentials, and keep the Orbit design language intact.
