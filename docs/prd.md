# Antro — Product Requirements

Derived from the [AgentDesk specification](reference/agentdesk-spec.md), renamed **Antro**, and
updated with the decisions made during design (Orbit direction, English-only UI with bidi chat,
multi-repo sessions, CLI-owned auth). Where this document and the original spec disagree, this
document wins.

## 1. Overview

Antro is a cross-platform desktop application (Linux first, then macOS/Windows) to manage,
orchestrate and interact with multiple AI coding agents through one graphical interface. It is
a GUI, chat-first alternative to terminal agent managers such as herdr.

**Core philosophy:** do not reinvent AI coding agents. Use their native CLI tools, SDKs and
officially supported interfaces as execution engines, and build a unified user experience
around them.

Supported ecosystems (initial): Claude Code, OpenCode, OpenAI Codex CLI, Gemini CLI /
Antigravity (`agy`), Grok Build (`grok`), other compatible coding agents, OpenAI-compatible API
endpoints, and custom CLI agents. Provider-agnostic and extensible.

## 2. Core principles

1. **Native agent execution.** Use each agent's official CLI/SDK. Never reimplement agent loops,
   tool execution, auth or context management.
2. **Unified experience.** One set of concepts: projects, sessions, messages, agent status, tool
   executions, permission requests, file changes, git, logs. Provider-specific capabilities stay
   reachable without breaking the unified UX (capability discovery drives the UI).
3. **Provider independence.** A project is not tied to a provider; each session can use a
   different agent/model/provider.
4. **Local-first.** Files, session metadata, config and state stay on the user's machine unless
   remote execution explicitly requires otherwise.
5. **Extensibility.** New adapters/providers can be added without modifying the core.
6. **CLI-owned auth.** No OAuth reimplementation, no subscription-token reuse/proxying. See
   [ADR 0003](adr/0003-auth-owned-by-cli.md).

## 3. Technology stack

| Component | Technology |
|---|---|
| Desktop framework | Tauri 2 |
| Backend | Rust |
| Frontend | Vue 3 + TypeScript |
| UI | Tailwind CSS + shadcn-vue |
| State | Pinia |
| Database | SQLite (sqlx) |
| Terminal | PTY (portable-pty) + xterm.js |
| Code / diff | Monaco or CodeMirror |
| IPC | Tauri commands + events |
| Agent protocol | ACP v1 (JSON-RPC/stdio) first; native stream-json / SDK fallbacks |
| Remote | SSH (later phase) |
| Secrets | OS credential store (keyring) |

## 4. Projects

A project is a local or remote development workspace: name, description, repository path(s),
git info, preferred agent/model, project instructions, environment config, associated sessions,
worktrees. Multiple independent projects; each with multiple concurrent sessions. Detect and
preserve existing agent instruction files (CLAUDE.md, AGENTS.md, …); never overwrite them
automatically.

## 5. Sessions

A session is one agent conversation/execution context belonging to a project: agent, provider,
model, working directory, **repository set** (project repo + linked repos), native session id,
execution state, message history, timestamps, optional worktree(s).

- Concurrent, independent sessions; start / pause (where supported) / resume / stop / archive /
  delete / duplicate-config / restore (where the agent supports it). Do not assume identical
  lifecycle support across agents.
- States: Initializing, Idle, Running, Waiting for Input, Waiting for Approval, Completed,
  Failed, Stopped. Transitions are owned by the backend and reflected in the UI.
- **Multi-repo:** a session may attach additional repositories (`session_repositories`, role
  project/linked). Changes and Git aggregate all repos the session touched; commits are per
  repository. See [ADR 0004](adr/0004-multi-repo-sessions.md).

## 6. Unified chat interface

The primary interaction is a modern chat UI, not a terminal:

- Streaming responses; markdown; code highlighting; copy; retry/edit-resend where supported;
  timestamps; tool-execution indicators; file-change summaries; error presentation; context /
  execution info when available.
- **Bidi-correct** rendering of Persian, Arabic, English and mixed RTL/LTR content, code blocks,
  file paths, URLs, inline code. A dedicated bidi-aware renderer isolates LTR runs inside RTL
  paragraphs. Text rendering is independent of terminal rendering.
- **The application UI is English-only.** Chat *content* may be any language; the chrome does
  not localize. See [ADR 0005](adr/0005-english-ui-bidi-chat.md).

## 7. Tool execution & approvals

Unified inspection of tool executions (file read/write/modify, shell, git, network, MCP):
name, input, status, output, errors, duration, approval requirement.

Permission requests surface as a graphical approval card: **Approve / Reject / Approve for this
session (where supported) / open details**. The underlying agent remains responsible for
enforcing its own permissions; Antro never silently bypasses them.

## 8. Git (first-class, multi-repo)

Repo detection; current branch; working-tree status; changed files; diff viewer; stage/unstage;
commit (per repo); branch create/switch; commit history; worktree management. Worktrees let
multiple agents work the same repo without sharing a working directory; creation is explicit and
transparent. In a multi-repo session, Git shows a merged, filterable history (one lane per repo)
and per-repo sync/stash state.

## 9. Files

Built-in explorer: directory navigation, preview, search, create/delete/rename, open in external
editor, changed-file indicators, diff integration. A repository switcher selects which repo the
tree shows. Not a full IDE replacement.

## 10. Terminal (optional panel)

Direct access to the project environment and native CLI processes: multiple tabs, independent
PTY sessions, shell/cwd selection, copy/paste, search, font config, ANSI colour. Each tab is
scoped to a repository/working directory. Not the primary agent interface; structured agent
events render as native UI, not raw terminal output.

## 11. Providers & models

Central provider management. Distinguish an **agent runtime** (e.g. OpenCode, Claude Code) from
an **API provider** (e.g. Anthropic API, OpenAI, xAI, OpenRouter, custom OpenAI-compatible).
Provider config: display name, type, auth method, endpoint, API-key reference, default model,
custom headers, timeout, extra options. API keys stored securely (OS store). Model management:
add/edit/remove, set default, associate with provider, per-model params. Model lists differ per
provider.

## 12. Remote machines (later phase)

Register SSH machines (name, host, port, username, auth method, default dir, available agents,
connection status). Run native agent CLIs remotely while controlling them from the local UI.
Remote execution layer is independent of local execution.

## 13. Security & compliance

- Use each agent's officially supported auth; never extract/copy/reuse subscription OAuth tokens;
  never impersonate official clients; never modify auth flows to bypass restrictions.
- API keys in OS credential storage; never exposed to the frontend unnecessarily; never in SQLite.
- No converting subscription credentials into a generic API gateway; no credential sharing or
  account rotation to circumvent limits; respect provider terms.
- Process isolation per session; graceful termination; cleanup of abandoned processes; prevent
  cross-project execution; restrict access to sensitive app data.
- Distinguish agent-executed vs user-executed vs approval-required commands; delegate security
  decisions to the native agent where possible.

## 14. UI structure (Orbit)

```
┌──────────────────────────────────────────────────────────────────────┐
│ [rail]  search (⌘K)                    machines · bell · New session  │
├──────────────────────────────────────────────────────────────────────┤
│  one large rounded panel                                             │
│   Dashboard  — or —  Session workspace                               │
│   session header (title · status · repos · agent · model)            │
│   tabs: Chat · Changes · Files · Terminal · Logs · Git               │
│   body + inspector (thin dividers, not card soup)                    │
└──────────────────────────────────────────────────────────────────────┘
```

Main navigation: Dashboard, Projects, Sessions, Machines, Providers, Settings.
Design tokens and rules: [design-system](design/design-system.md). Reference screens:
[design/screenshots](design/screenshots/) and the offline
[Orbit export](design/orbit-workspace-tabs.html).

## 15. MVP scope

A small but complete workflow:

1. Native desktop app (Linux).
2. Project management.
3. Multiple sessions per project; **multi-repo sessions**.
4. Claude Code, OpenCode and Codex adapters.
5. Unified graphical chat with streaming.
6. Process lifecycle management.
7. Tool-execution visualization.
8. Permission approval interface.
9. Basic Git (multi-repo aggregation) + file explorer + diff viewer.
10. Optional terminal panel.
11. Bidi-correct chat (Persian/English mixed); English UI.

Remote execution, advanced provider management and extensive customization follow the MVP.

## 16. Non-goals

Not building a new AI agent; not replacing agent execution engines; not replacing VS Code/full
IDEs; not reimplementing provider auth; not an API proxy for subscription credentials; not
circumventing provider limits; not forcing identical internal functionality across agents.

## 17. Acceptance criteria (initial release)

- Create/manage multiple projects; run multiple independent agent sessions.
- Each agent runs through its supported native interface.
- Communicate with agents without a terminal; responses stream into the GUI.
- Persian + mixed RTL/LTR messages render correctly; UI is English.
- Agent tool calls and permission requests are visible and actionable.
- Inspect file changes and git across **all repos a session touched**.
- Agent processes are managed reliably (start/stop/resume, no orphans).
- Provider-specific functionality preserved where needed.
- Adding another agent requires no core redesign.
- API keys/secrets managed securely; no subscription-token reuse.
