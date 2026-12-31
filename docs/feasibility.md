# Feasibility — can Antro be a chat-first, GUI herdr?

**Verdict: yes.** Every agent we care about exposes an official, structured, scriptable
interface (headless JSON streams, an SDK/server, or ACP), and every one of them keeps its own
login. Antro can therefore be a GUI chat workspace on top of the real CLIs without
reimplementing agents and without touching OAuth tokens. The recommended strategy is
**ACP-first with per-agent native fallbacks** ([ADR 0002](adr/0002-acp-first-with-native-fallbacks.md)).

Date of research: 2026-12-30. Local probes were run on this machine (Linux, Rust 1.99.1,
Node 24, pnpm 12, webkit2gtk-4.1 present).

---

## 1. The bar: what herdr does

[herdr](https://herdr.dev) ([herdrdev/herdr](https://github.com/herdrdev/herdr)) is a
terminal-native agent multiplexer:

- A background server owns real terminal processes; clients attach/detach; work survives
  closing the terminal or dropping SSH.
- Concept model: workspace → tab → pane; an *agent* is a process in a pane.
- Agent states (`working`, `blocked`, `idle`, `done`) detected from the foreground process and
  terminal-output heuristics; native session restore for Claude Code, Codex, OpenCode, Grok.
- A local socket API + CLI so agents themselves can spawn panes, prompt each other, wait on
  state; remote machines over SSH; single Rust binary.

**What Antro keeps:** the concept model (project → session), glanceable states, persistence,
remote execution, agent-native control.
**What Antro changes:** the surface is a GUI chat workspace; states and tool calls come from
**structured protocols**, not screen-scraping; approvals are first-class UI; changes/git are
aggregated across every repo a session touches.

Screen-scraping is exactly the fragile part we avoid: it breaks on any TUI redraw, locale or
version change. Structured protocols give us typed messages, tool calls, permission requests
and session ids for free.

---

## 2. Local verification (this machine)

### 2.1 Claude Code 2.1.358 — headless streaming works

`claude --help` confirms the flags Antro needs:

| Need | Flag |
|---|---|
| Non-interactive | `-p / --print` |
| Structured output | `--output-format text \| json \| stream-json` |
| Multi-turn input over stdin | `--input-format stream-json` |
| Token-level streaming | `--include-partial-messages` |
| Permission host | `--permission-prompts host \| none`, `--permission-prompt-tool <mcp tool>`, `--permission-mode default \| acceptEdits \| dontAsk \| plan \| bypassPermissions \| manual` |
| Tool policy | `--allowedTools`, `--disallowedTools` |
| **Multi-repo** | `--add-dir <directories...>` |
| Sessions | `--resume <id>`, `--session-id <uuid>`, `--fork-session`, `--continue`, `--bg` (background), `--no-session-persistence` |
| MCP | `--mcp-config`, `--strict-mcp-config` |

Live probe (see `scripts/probe/claude-stream.mjs`):

```console
$ claude -p "Reply with exactly: OK" --output-format stream-json --verbose --max-turns 1
{"type":"system","subtype":"init","cwd":"/tmp/opencode/antro-probe",
 "session_id":"25b39032-4fba-458b-8a4c-bf9c75a4ff45",
 "tools":["Task","Bash","Edit","Read","Write","WebSearch",...],
 "model":"claude-sonnet-5-6","permissionMode":"default",
 "apiKeySource":"none","claude_code_version":"2.1.358", ...}
```

Two things matter here:

- We get a typed `init` event with `session_id`, tools, model and permission mode — enough to
  drive the whole UI.
- `apiKeySource: "none"` means the CLI is using its own stored (subscription) auth. **Antro
  never sees a token.** This is exactly the auth model we want.

Adapter recordings (`src-tauri/tests/fixtures/claude/`, sanitized) with
`--input-format stream-json --include-partial-messages --permission-prompts none` showed:

- One process serves several turns; each turn ends with a `result` event.
- Each content block arrives as its own `assistant` event, after its `stream_event` deltas.
- A refused tool emits `system/permission_denied`, then an error `tool_result`.
- After the process tree is killed mid-answer, `--resume <id>` keeps the same `session_id` and
  the conversation (live test `live_claude_stop_then_resume`).
- With `--permission-prompts host --permission-prompt-tool stdio` each prompt is a
  `control_request` (`can_use_tool`, with `permission_suggestions`); the CLI waits for a
  `control_response`. Applying every suggestion also enables `acceptEdits`, after which `mkdir` and
  `Write` ran unprompted; applying only the `addRules` entry covered just that command.
- `get_usage` returns plan limits with reset times and `initialize` returns models, commands and
  account labels, both with no prompt sent. Many `rate_limits` keys are `null` and unnamed in any
  public doc; whether limit-reset grants appear there is **unverified**.
- Slash commands sent as user text (`/context`, `/usage`) answer as a synthetic `assistant`
  message with `num_turns: 0`.
- OpenCode 2.7.0 (`opencode acp`): `session/new` returns model, effort and mode as `configOptions`;
  `session/request_permission` is honoured when `edit`/`bash` are set to `ask`; a prompted model
  becomes the CLI's default model.
- `claude auth status` prints JSON with `loggedIn`; Antro reads only that field.

### 2.2 OpenCode 2.7.0 — native ACP server works

`opencode acp` starts an Agent Client Protocol server over stdio. Live probe
(`scripts/probe/acp-handshake.mjs`, no dependencies):

```text
>> {"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,
    "clientCapabilities":{"fs":{"readTextFile":false,"writeTextFile":false},"terminal":false}}}
<< {"jsonrpc":"2.0","id":1,"result":{
     "protocolVersion":1,
     "agentCapabilities":{"loadSession":true,
       "sessionCapabilities":{"additionalDirectories":{},"close":{},"delete":{},"fork":{},"list":{},"resume":{}},
       "promptCapabilities":{"embeddedContext":true,"image":true},
       "mcpCapabilities":{"http":true}},
     "authMethods":[{"id":"opencode-login","name":"Login with opencode",
                     "description":"Run `opencode auth login` in the terminal"}],
     "agentInfo":{"name":"OpenCode","version":"2.7.0"}}}
>> {"jsonrpc":"2.0","id":2,"method":"session/new","params":{"cwd":"…","mcpServers":[]}}
<< {"jsonrpc":"2.0","id":2,"result":{"sessionId":"ses_d3911e42dffe…",
     "configOptions":[{"id":"model","type":"select","currentValue":"opencode-go/qwen4-max",
                       "options":[{"value":"opencode/big-pickle",…}, …]}]}}
```

This single handshake proves four requirements at once:

1. **Structured sessions** (`session/new`, `sessionId`, resume/fork/list/close capabilities).
2. **Multi-repo** (`sessionCapabilities.additionalDirectories`).
3. **Model/provider choice** (`configOptions` listing `provider/model`).
4. **CLI-owned auth** — the agent literally tells the host: *run `opencode auth login` in the
   terminal*. Antro surfaces that as a button; it never handles credentials.

OpenCode additionally ships: `opencode run --format json`, `--session`, `--worktree`,
`--model provider/model#variant`; `opencode auth login/list`; `opencode api` (OpenAPI
operations against the background server); `opencode service`. Its server API has Session,
**Permission**, Filesystem, **PTY**, **Worktree**, VCS and Event groups, and `@opencode/sdk`
can embed the server in-process (`OpenCode.create()`, `sessions.create/prompt`, event streams).

### 2.3 Codex app server (2026-12-31, codex-cli 0.180.0)

Probed with `scripts/probe/codex-app-server.mjs`. Command and file change requests reach the
client; declining left no file behind. Approving a command does **not** lift the sandbox: under
`read-only` an approved write still failed, so Antro uses `workspace-write`.

### 2.4 Not installed here yet

`gemini`/`agy` and `grok` are not installed on this machine. Installing and probing them
is a Phase 0 exit task (their interfaces are documented below and are equally scriptable).

---

## 3. Per-agent execution matrix

| Agent | Structured interface | Streaming | Permissions / approvals | Resume | Multi-repo | Auth (owned by CLI) | ACP |
|---|---|---|---|---|---|---|---|
| **Claude Code** | `claude -p --input-format stream-json --output-format stream-json`; Claude Agent SDK (TS/Python) | `stream-json` + `--include-partial-messages` | `--permission-prompt-tool` (MCP) / `--permission-prompts host`; SDK `canUseTool`; permission modes | `--resume`, `--session-id`, `--fork-session`, `--bg` | `--add-dir` | `claude login` (subscription) or `ANTHROPIC_API_KEY`; **never reuse OAuth tokens** | official adapter `@agentclientprotocol/claude-agent-acp` (wraps the Agent SDK) |
| **OpenCode** | native `opencode acp`; server HTTP/SSE + `@opencode/sdk`; `run --format json` | ACP `session/update`; server events | ACP `session/request_permission`; server Permission API; `--auto` only on explicit user opt-in | `session/load`, resume, fork; server sessions | ACP `additionalDirectories`; server worktrees | `opencode auth login` per provider (Anthropic, OpenAI, xAI, OpenRouter, custom…) | **native** |
| **Codex CLI** | `codex exec --json` (JSONL events); app-server / `codex mcp`; `exec resume`/`fork` | JSONL `item.*` events | sandbox modes (`read-only`, `workspace-write`, `danger-full-access`) + `approval_policy`; exec defaults changed across versions (0.174/0.175) → pin + probe | `codex exec resume <id>` / `--last`, `fork` | `--add-dir`, `-C`; resume reuses workspace roots | `codex login` (ChatGPT) or `CODEX_API_KEY` | adapter `zed-industries/codex-acp` → `agentclientprotocol/codex-acp` (Rust, app-server) |
| **Gemini CLI / Antigravity (`agy`)** | `gemini -p --output-format json \| stream-json`; `--acp` native | `stream-json` events: `init`, `message`, `tool_use`, `tool_result`, `result` | `--approval-mode default \| auto_edit \| yolo`; headless denies prompts unless policy allows; `--skip-trust` | `-r latest \| <id>` | `--include-directories` | Google login (CLI flow) or `GEMINI_API_KEY`; headless needs persisted `selectedAuthType`. **`agy` replaced `gemini` for individual tiers on 2026-06-18** → support both | **native** (`--acp` / `agy acp`) |
| **Grok Build (`grok`)** | `grok -p --output-format streaming-json \| json`; ACP agent mode (stdio) | `streaming-json` | approval modes / tool allow-deny lists; avoid `--yolo` | `--resume <id>`, `-c`, `grok sessions list` | `--cwd`, `--worktree` | `grok login` (`--device-auth` for headless boxes) or `XAI_API_KEY`; X subscription | ACP agent mode |
| **Custom / OpenAI-compatible** | Antro's own API adapter (chat completions) | SSE | Antro-side policy (no native agent loop) | Antro-side history | n/a | API key in OS keychain (an Antro-owned secret, **not** a subscription token) | n/a |

Notes:

- **Codex exec approval semantics drift.** Older guides use `--full-auto` (removed); recent
  versions changed the default approval policy and added automatic review. Antro must pin a
  minimum version, probe `codex exec --help` at startup, and never assume flags.
- **Gemini headless auth.** Non-interactive runs refuse to start unless an auth method is
  persisted (`selectedAuthType` in `~/.gemini/settings.json`); a bare env var is not enough.
  Antro detects this and offers the official login.
- **Headless ≠ success.** A headless run that hits an unanswerable permission prompt can exit
  `0` with empty output. Antro treats empty output as failure and prefers interactive-capable
  modes (ACP / permission host) so approvals reach the UI.

---

## 4. Auth model (the key requirement)

Antro's rule: **the CLI owns login; Antro owns the experience.**

- No OAuth implementation in Antro. No reading, copying, refreshing or reusing subscription
  tokens. No turning subscription credentials into a generic API gateway. No account rotation
  or rate-limit circumvention. No impersonating official clients.
- Each agent authenticates through its own official flow. Antro only **detects** status
  (ACP `authMethods`, `codex login status`, `opencode auth list`, CLI exit codes) and, when
  missing, shows a button that opens the official login in a terminal panel (PTY). The CLI
  runs the browser/device flow and stores its own credentials.
- Evidence: OpenCode's ACP `initialize` returns `authMethods` instructing the host to run
  `opencode auth login`; Claude's `init` event reports `apiKeySource` without exposing tokens.
- Plain API providers (OpenAI, Anthropic API, xAI, OpenRouter, custom OpenAI-compatible) use
  API keys stored in the **OS credential store** (keyring/Secret Service/Keychain/Credential
  Manager), never in SQLite, never exposed to the frontend.
- This matches the AgentDesk spec §16 (security & compliance) and keeps Antro on the right side
  of provider terms.

See [ADR 0003](adr/0003-auth-owned-by-cli.md).

---

## 5. Permissions & approvals

| Path | Mechanism | Antro UI |
|---|---|---|
| ACP (OpenCode, Gemini/agy, Grok, adapters) | `session/request_permission` request → client response | Approval card: **Approve / Approve for session / Reject**, with tool name, input, diff/command |
| Claude native | `--permission-prompt-tool mcp__antro__approval` (Antro runs a tiny MCP stdio server) or Agent SDK `canUseTool`; `--permission-prompts host` | same card |
| Codex | `approval_policy` + sandbox; escalations surfaced | same card; never default to bypass |
| Gemini headless | `--approval-mode` + policy engine | prefer ACP so prompts reach the UI; otherwise explicit per-session pre-authorization |

Antro **never silently bypasses** an agent's permission mechanism. "Approve for session" maps
to the agent's own session-scoped allowance where supported; the agent remains the enforcer.

---

## 6. Multi-repo sessions

A single task often touches several repos. Supported natively:

- Claude Code `--add-dir`
- OpenCode ACP `sessionCapabilities.additionalDirectories` (+ server worktrees)
- Codex `--add-dir` / workspace roots (resume reuses them)
- Gemini `--include-directories`
- Grok `--cwd` / worktree

Antro models this as `session.repositories[]` (role `project` | `linked`, path, branch/worktree).
**Changes** and **Git** aggregate every repo the session touched; commits are created **per
repository** (Git cannot commit across repos). See [ADR 0004](adr/0004-multi-repo-sessions.md).

---

## 7. Risks & mitigations

| Risk | Mitigation |
|---|---|
| CLI flag / protocol drift between versions | Pin minimum versions; capability probes at startup; per-adapter contract tests; graceful degradation |
| ACP adapters lag the vendor CLI | Per-agent **native fallback** (stream-json / exec --json / server SDK); ACP v1 is stable, v2 is preview — don't depend on v2 yet |
| Headless permission stalls (exit 0, empty output) | Treat empty output as failure; prefer ACP / permission-host modes; watchdogs + clear error UI |
| Orphaned agent processes | Process groups, kill-tree on stop/exit, supervisor reaping, per-session cwd jail |
| Temptation to screen-scrape | Only as a last-resort PTY fallback for agents with no structured output; never the primary path |
| Mixed RTL/LTR chat breaking | Bidi-aware renderer: isolate LTR runs (code, paths, URLs) inside RTL paragraphs; Vazirmatn for fa text; UI stays English |
| Provider ToS / auth compliance | CLI-owned auth only; no token reuse/proxying; document per-provider terms |
| Windows PTY (ConPTY), macOS notarization | Linux first; portable-pty abstracts ConPTY; packaging in a later phase |
| Large transcripts / logs | Virtualized lists, incremental persistence, separate blob storage for big logs |

---

## 8. Sources

Official / primary:

- herdr — https://herdr.dev/docs · https://github.com/herdrdev/herdr
- Claude Code programmatic usage — https://code.claude.com/docs/en/headless · CLI reference · Agent SDK
- OpenCode — https://opencode.ai/docs/sdk/ · https://opencode.ai/docs/server/ · `opencode --help` (v2.7.0, local)
- Codex non-interactive mode — https://developers.openai.com/codex/non-interactive-mode · `codex exec` reference
- Gemini CLI headless — https://github.com/google-gemini/gemini-cli/blob/main/docs/cli/headless.md · automation tutorial
- Antigravity CLI (`agy`) — headless + `agy acp` (Gemini CLI successor for individual tiers, 2026-06-18)
- Grok Build — https://github.com/xai-org/grok-build · https://x.ai/cli (headless + ACP agent mode)
- Agent Client Protocol — https://agentclientprotocol.com/protocol/overview · https://github.com/agentclientprotocol/agent-client-protocol · official adapters (`claude-agent-acp`, `codex-acp`, `gemini --acp`, `opencode acp`, `agy acp`)

Local probes (this machine, 2026-12-30): `claude --help`, `claude -p … --output-format stream-json`,
`opencode --help`, `opencode acp` ACP `initialize` + `session/new` handshake. Scripts and captured
output live in [`scripts/probe/`](../scripts/probe/).
