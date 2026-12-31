# Architecture

Five layers, one direction of dependency: UI → IPC → Core → Adapters → Engines.
The core never imports agent-specific code; agents plug in through adapters.

```
┌──────────────────────────────────────────────────────────────────────┐
│ Desktop UI — Vue 3 + TS + Tailwind + shadcn-vue + Pinia                 │
│ Dashboard · Session workspace (Chat/Changes/History/Logs, Files panel) │
│ Providers · Machines · Settings                                        │
├──────────────────────────────────────────────────────────────────────┤
│ Tauri 2 IPC — commands (request/response) + events (stream)             │
├──────────────────────────────────────────────────────────────────────┤
│ Rust core                                                              │
│  SessionManager · AdapterRegistry · ProcessSupervisor · EventBus        │
│  GitService · FileService · PtyService · Storage(SQLite) · Secrets(OS)  │
│  Settings · PermissionBroker                                           │
├──────────────────────────────────────────────────────────────────────┤
│ Adapter layer (one per agent)                                          │
│  AcpAdapter (generic ACP client)                                       │
│  ClaudeCodeAdapter · OpenCodeAdapter · CodexAdapter · GeminiAdapter     │
│  GrokAdapter · OpenAiCompatibleAdapter · CustomCliAdapter (PTY)         │
├──────────────────────────────────────────────────────────────────────┤
│ Execution engines — official CLIs / SDKs / ACP servers / PTY / HTTP     │
└──────────────────────────────────────────────────────────────────────┘
```

## 1. Desktop UI (Vue 3)

- **Shell:** slim icon rail (Dashboard, Projects, Sessions, Machines, Providers, Settings),
  search-first top bar (⌘K), one large rounded panel. Orbit design language
  ([design-system](design/design-system.md)).
- **Session workspace tabs:** Chat, Changes, Graph (Logs to come), and a Files side panel. Git
  actions are user-initiated only (ADR 0008); there is no terminal.
- **Chat renderer:** bidi-aware. RTL paragraphs (fa/ar) with isolated LTR runs for code, paths,
  URLs; markdown + syntax highlighting; streaming deltas; tool-call cards; permission cards.
  UI chrome is English-only ([ADR 0005](adr/0005-english-ui-bidi-chat.md)).
- **State:** Pinia stores per domain (projects, sessions, messages, agents, providers, git,
  terminal). The UI is a pure consumer of core events; it never talks to a CLI directly.
- **Diff:** unified diffs from `git`, rendered by the UI; no editor component.

## 2. IPC (Tauri 2)

- **Commands** (invoke): CRUD projects/sessions, start/send/stop/resume, approve/reject,
  git ops, file ops, provider config, settings.
- **Events** (emit): a single typed stream `antro://event` carrying `AntroEvent` (below),
  plus high-frequency channels for message deltas and PTY bytes.
- The frontend never receives secrets; API keys stay in the core/OS store.

## 3. Rust core

| Module | Responsibility |
|---|---|
| `SessionManager` | session lifecycle (init/idle/running/waiting_input/waiting_approval/completed/failed/stopped), per-session repo set, worktree attach |
| `AdapterRegistry` | register adapters, capability discovery, version/auth probes |
| `ProcessSupervisor` | spawn in a process group, track children, graceful stop, kill-tree, reap orphans, cwd jail to session repos |
| `EventBus` | normalize adapter output into `AntroEvent`, persist, fan out to UI |
| `PermissionBroker` | receive permission requests, surface to UI, forward the user's decision back to the agent; never bypass |
| `workspace` | repositories a session changed (from its tool calls and file times), status, diffs, commit graph, file listing and preview; the git actions of ADR 0008 |
| `FileService` | tree, read/write/rename/delete, search, changed-file markers |
| `PtyService` | portable-pty sessions (ConPTY on Windows), tabs, resize, ANSI |
| `Storage` | SQLite via sqlx, migrations; big logs/blobs stored separately |
| `Secrets` | OS credential store via `keyring` (Antro-owned API keys only) |
| `Settings` | app prefs, fonts, language of chat content, theme |

### Unified event schema (`AntroEvent`)

```text
session.status      { session_id, state, agent, model }
message.delta       { session_id, message_id, role, text_delta }
message.complete    { session_id, message_id, role, content, usage? }
tool.start          { session_id, call_id, name, input }
tool.update         { session_id, call_id, status, output_delta }
tool.end            { session_id, call_id, status, output, duration_ms }
permission.request  { session_id, request_id, tool, input, options[] }
permission.resolved { session_id, request_id, decision }
file.changed        { session_id, repo, path, kind, additions, deletions }
git.updated         { session_id, repo, branch, ahead, behind, dirty }
log                 { session_id, level, source, message }
usage               { session_id, tokens_in, tokens_out, cost? }
```

Adapters translate native output into these events; the UI only ever sees `AntroEvent`.

Implemented so far: `session.status`, `message.delta`, `message.complete`, `tool.start`,
`tool.end` (status `ok | error | denied | stopped`), `permission.request`, `permission.resolved`
(decision `allow | allow_session | reject | cancelled`), `usage`, and `log` (`session_id` is optional
for app-level messages). The rest arrive with their phases.

## 4. Adapter layer

### Adapter trait (conceptual)

```rust
trait AgentAdapter {
    fn id(&self) -> &str;
    fn detect(&self) -> Detection;            // installed? version? path?
    fn auth_status(&self) -> AuthStatus;      // signed-in? which method? (no tokens)
    fn capabilities(&self) -> Capabilities;   // streaming, resume, fork, permissions,
                                              // multi_dir, worktrees, models, …
    async fn start(&self, cfg: SessionConfig) -> SessionHandle;
    async fn send(&self, h: &SessionHandle, input: UserInput);
    async fn stop(&self, h: &SessionHandle);
    async fn resume(&self, native_session_id: &str) -> SessionHandle;
    async fn respond_permission(&self, h: &SessionHandle, req: &str, decision: Decision);
    fn events(&self, h: &SessionHandle) -> EventStream; // -> AntroEvent
}
```

`Capabilities` drives the UI: only supported actions are shown (e.g. hide "fork" if the agent
can't fork; hide "approve for session" if not supported).

### Strategy: ACP-first, native fallback ([ADR 0002](adr/0002-acp-first-with-native-fallbacks.md))

- **`AcpAdapter`** — one generic ACP v1 client (JSON-RPC over stdio) used by any agent that
  speaks ACP: OpenCode (`opencode acp`), Gemini/Antigravity (`--acp` / `agy acp`), Grok (agent
  mode), and the official Claude/Codex adapters.

  | ACP | Antro |
  |---|---|
  | `initialize` | capabilities + authMethods |
  | `session/new` / `session/load` | start / resume |
  | `session/prompt` | send |
  | `session/update` (`agent_message_chunk`, `tool_call`, `tool_call_update`, `plan`) | message/tool/plan events |
  | `session/request_permission` | permission.request → UI → response |
  | `session/cancel` | stop |
  | `additionalDirectories` | multi-repo |

- **Native adapters** when ACP is absent or lags the CLI:
  - `ClaudeCodeAdapter`: `claude -p --input-format stream-json --output-format stream-json
    --include-partial-messages --permission-mode default --permission-prompts host
    --permission-prompt-tool stdio [--resume …]` (`--add-dir` in Phase 6). Approval requests arrive
    as `control_request` lines on stdout and are answered on stdin. This wire format is not publicly
    documented, so it is pinned by the minimum CLI version and recorded fixtures.
    "Approve for session" applies only the CLI's suggested `allow` rules, rewritten to
    `destination: session`; its broader suggestions (directory access, `acceptEdits` next to a
    shell command) are dropped, and nothing is written to settings files. It lasts as long as the
    agent process.
  - `CodexAdapter`: `codex app-server` (see Codex below).
  - `OpenCodeAdapter`: ACP, or the server/SDK (`@opencode/sdk` / HTTP+SSE) for richer
    permission/worktree/PTY APIs.
  - `GeminiAdapter`: `--acp` preferred; else `-p --output-format stream-json --approval-mode …`.
  - `GrokAdapter`: ACP agent mode; else `-p --output-format streaming-json`.
  - `OpenAiCompatibleAdapter`: streaming chat completions (base URL, key ref, model, headers,
    timeout). No native agent loop.
  - `CustomCliAdapter`: PTY fallback for arbitrary CLIs (last resort; no structured events).

### Account report

`AgentAdapter::account()` is optional and returns one generic shape (facts, limit meters,
breakdown, models, slash commands, offers, unrecognised data) that the Providers screen and the chat header badges render without
knowing the agent. A new provider fills in what its CLI offers. Claude Code answers this over the
control protocol (`initialize`, `get_usage`) without a model turn. The registry of adapters is the
extension point; there is no separate factory, since adapters are built once and hold no state.
Token totals in `usage_records` are Antro's own count from `usage` events.

### Processes

The window and the core are separate processes (ADR 0006). The window has one command,
`core_call(method, params)`, and relays the core's events.

### While a turn runs

A message can wait in `queued_messages` until the turn succeeds (the core sends it, window open
or not), or, where the adapter has `steering`, be written into the running turn. Claude Code
takes it up after the current tool; if the answer is already being written it gets a turn of its
own, and `--replay-user-messages` tells the two apart. The approval mode changes at once
(`set_permission_mode`); requests already on screen still need an answer.

### Model and effort

Both are stored per session. They apply from the next turn, which restarts the agent process and resumes
the same conversation with `--model` / `--effort`. The choices come from the account report.

### Sounds

The window picks a sound from the event stream (finished, approval, question, failure). There is
no question event, so a turn ending in a question mark counts as one. Custom files stay in the
window's local storage. A closed window makes no sound.

### Codex

Driven over `codex app-server` (JSON-RPC on stdio), because `codex exec` cannot hand a permission
request to the client. The sandbox is always `workspace-write`, with attached folders as extra
writable roots. **Ask** and **Approve everything** use the `untrusted` policy, under which only
commands Codex knows to be read-only run unasked; **Auto** uses `on-request`. A changed mode
applies from the next turn, except approving everything, which Antro does itself. "Approve for
session" is not offered. Terminal sessions are not imported. The user signs in with `codex login`;
Antro reads only the exit code of `codex login status`.

OpenAI allows local and open-source applications to use app-server sign-in, not commercial or
hosted services, and recommends moving to Sign in with ChatGPT
([app server docs](https://learn.chatgpt.com/docs/app-server)).

### OpenCode

Driven over ACP (`opencode acp`). The adapter's translator does the handshake, queues the first
prompt and resumes with `session/resume`. OpenCode allows shell and edits by default, so Antro asks
for `edit` and `bash` to prompt unless the user has permission rules of their own, which are then
left alone. "Always allow" is not offered: it may outlive the session. Go plan limits come from
`opencode api GET /api/experimental/usage/limits` and totals from `opencode stats --json`. Not yet
read: OpenCode's terminal sessions and the plan mode.

### Accounts

An agent with the `accounts` capability can be signed in more than once: each extra account is a
config folder, passed to Claude Code as `CLAUDE_CONFIG_DIR` (with inherited API key and endpoint
variables removed). The default sign-in gets no variable. A session keeps its account for life, so
one workspace's conversation never continues under another. Projects have a default account.
Sign-in is done with the official CLI in a terminal (ADR 0003).

### Skills

The user registers folders holding `SKILL.md` files. Chosen skills are asked for in plain English
appended to the message, so every agent understands it. Which skills a session read or wrote is
worked out from its successful tool calls (`session_skills`); an indirect read is not seen.

### Local settings

Appearance and custom sounds are files in the window's config folder (`preferences.json`,
`sounds/`), so a person or an agent can edit them. The shipped skills (`skills/`) are written
next to them. Nothing there changes what an agent may do.

### Session details

`session_details` asks the agent about one conversation without a model turn: Claude Code over
control requests (`get_context_usage`, `mcp_status`) in a resumed process that persists nothing,
OpenCode through `opencode api`. The UI renders the generic answer.

### Terminal sessions

An adapter may list conversations started in the agent's own terminal and read their history.
Claude Code keeps them as JSON lines under `~/.claude/projects` (undocumented format, read only).
Importing one links its native id, so Antro resumes the same conversation; the transcript is
copied in again whenever a terminal has added to it.

## 5. Storage (SQLite)

```text
projects(id, name, description, path, preferred_agent, preferred_model, instructions, …)
sessions(id, project_id, title, agent, provider, model, native_session_id, state,
         cwd, created_at, last_activity_at, …)
session_repositories(session_id, repo_path, role, branch, worktree_path)   -- multi-repo
messages(id, session_id, role, content, created_at, …)
tool_calls(id, session_id, message_id, name, input, output, status, duration_ms)
permission_requests(id, session_id, tool, input, options, decision, decided_at)
execution_events(id, session_id, ts, level, source, payload)
agents(id, kind, display_name, version, auth_status, capabilities_json)
providers(id, type, display_name, base_url, api_key_ref, default_model, headers, timeout)
provider_models(provider_id, model_id, params_json)
machines(id, name, host, port, username, auth_method, default_dir, status)
worktrees(id, repo_path, path, branch, session_id)
terminal_sessions(id, session_id, shell, cwd, …)
application_settings(key, value)
```

Secrets are **references** (`api_key_ref`) into the OS credential store, never values.
Session history preserves the original agent/provider identifiers.

## 6. Security & process safety

- CLI-owned auth; no token extraction/reuse/proxying ([ADR 0003](adr/0003-auth-owned-by-cli.md)).
- Permission decisions are forwarded to the agent; the agent enforces. Antro never bypasses.
- Each session runs in its own process group; stop = graceful then kill-tree; supervisor reaps
  on exit; cwd restricted to the session's repos.
- Distinguish agent-executed commands, user-executed commands (terminal), and commands needing
  approval; delegate security decisions to the native agent wherever possible.
- API keys never reach the frontend; SQLite stores references only.

## 7. Remote execution (later phase)

SSH machines run the same official CLIs remotely; the local UI drives them through the same
adapter/event contract (a remote transport behind the adapter). Designed independently of the
local execution layer so local and remote sessions share one UI.
