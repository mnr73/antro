# Roadmap — phased plan

Each phase has a **goal**, **work**, and an **exit gate** (objective, testable). Do not start a
phase before the previous gate passes. Phases 1–5 (+ the multi-repo basics of 6) are the **MVP**.
Effort is a rough solo/small-team estimate, not a commitment.

Legend: ✅ done · 🔜 next · ⬜ later

---

## Phase 0 — Feasibility & foundations ✅ (this repo)

**Goal:** prove we can build a chat-first GUI herdr on official CLIs with CLI-owned auth; lock
the design and the plan.

**Work**
- Research herdr and every target agent's structured interface; write [feasibility](feasibility.md).
- Live-probe Claude Code (`-p --output-format stream-json`) and OpenCode (`opencode acp`
  handshake) on this machine — both pass.
- Lock the **Orbit** design direction; export reference + screenshots + tokens.
- Write PRD, architecture, ADRs, this roadmap; set up repo + probe scripts.

**Exit gate**
- [x] Feasibility doc with per-agent matrix + auth model + risks.
- [x] Claude stream-json probe returns a typed `init` event with `session_id`.
- [x] OpenCode ACP `initialize` + `session/new` succeed; capabilities + authMethods observed.
- [ ] Install + probe Codex (`codex exec --json`), Gemini/Antigravity (`--acp` / `-p stream-json`),
      Grok (`grok -p` / ACP). Record results in feasibility §2.3.
- [x] Design reference + tokens committed.

---

## Phase 1 — App shell & core skeleton 🔜

**Goal:** a running Tauri app with the Orbit shell, a Rust core, SQLite, and real project CRUD.

**Work**
- Scaffold Tauri 2 + Vue 3 + TS + Tailwind + shadcn-vue + Pinia; Linux dev build.
- Rust core: config, SQLite (sqlx) + migrations, event bus, settings, OS-keyring secrets.
- Orbit shell: icon rail, search-first top bar (⌘K palette stub), one rounded panel.
- Projects: create/open/list/edit/delete; repo detection; Dashboard wired to real data.
- IPC contract + `AntroEvent` types shared between Rust and TS (codegen or hand-mirrored).

Status (2026-12-30): the Work items are implemented and core tests pass. The app launches under
`pnpm tauri dev` and migrates a fresh database. Boxes stay open until checked by hand in the desktop
window: Orbit match, project create + restart, and **Settings → Send test event**.

**Exit gate**
- [ ] `pnpm tauri dev` runs on Linux; shell matches Orbit.
- [ ] Create a project pointing at a real repo; it persists across restarts (SQLite).
- [ ] Dashboard lists projects/sessions from the DB (no sample data in the real path).
- [ ] Event bus round-trips a test event to the UI; migrations run cleanly.

---

## Phase 2 — Adapter framework + first agent (Claude Code)

**Goal:** a real Claude Code session driven from the chat UI with streaming and tool cards.

**Work**
- `AgentAdapter` trait + `AdapterRegistry` + capability discovery + version/auth probes.
- `ProcessSupervisor`: process groups, stop/kill-tree, reaping, cwd jail.
- Generic **ACP client** (`AcpAdapter`) in Rust (JSON-RPC/stdio).
- `ClaudeCodeAdapter`: native `stream-json` in/out (multi-turn), `--include-partial-messages`,
  `--resume`/`--session-id`; normalize to `AntroEvent`.
- Chat UI: streaming deltas, markdown/code, tool-call cards, session header/status, stop/resume.

Status (2026-12-30): started before the Phase 1 manual checks, at the owner's request. Claude Code
runs end to end; checked boxes are covered by tests (stop/resume also by a live run). The other two
need a hand check in the desktop window. The generic ACP client is **not built yet**: nothing uses
it before Phase 4. Until Phase 3, anything that needs approval is denied by Claude Code itself.

**Exit gate**
- [ ] Start a Claude session from the UI; send a prompt; see streamed tokens + tool calls.
- [x] Stop mid-run kills the process tree (no orphans); resume continues the same native session.
- [ ] Capability flags correctly hide unsupported actions.
- [x] Contract test: recorded stream-json fixtures replay into the expected `AntroEvent`s.

---

## Phase 3 — Permissions & approvals

**Goal:** first-class, safe approval flow that never bypasses the agent.

**Work**
- `PermissionBroker`; approval card UI (Approve / Approve for session / Reject / details).
- Claude: `--permission-prompts host --permission-prompt-tool stdio`; requests and answers travel
  as `control_request` / `control_response` lines (the Agent SDK `canUseTool` transport).
- ACP: `session/request_permission` → UI → response.
- Audit log of decisions; "approve for session" maps to native session-scoped allowances.

Status (2026-12-30): implemented for Claude Code. Checked boxes are covered by tests against a fake
CLI and by the live test `live_claude_approvals`; the approval card still deserves a hand check in
the desktop window. ACP permissions arrive with the ACP client in Phase 4.

**Exit gate**
- [x] A tool that needs approval pauses the agent and shows the card; Approve resumes it; Reject
      is honored by the agent.
- [x] "Approve for session" suppresses re-prompting within that session only.
- [x] No code path bypasses permissions; decisions are persisted and auditable.

---

## Phase 4 — OpenCode + Codex adapters; providers & models

**Goal:** three switchable agents per session; provider/model management; CLI-owned auth UX.

**Work**
- `OpenCodeAdapter` via ACP (and/or server/SDK for permission/worktree/PTY APIs).
- `CodexAdapter` via `codex exec --json` (+ resume/fork), sandbox + approval policy; pin version,
  probe flags.
- Auth-status detection + "Sign in" button that opens the official CLI login in a PTY panel.
- Providers & Models UI (agent runtime vs API provider; API keys → OS store; model lists).

**Exit gate**
- [ ] Create sessions with Claude Code, OpenCode and Codex; switch agent per session.
- [ ] Each streams, shows tools, and routes approvals through the same UI.
- [ ] Missing auth is detected and the official login flow completes from within Antro.
- [ ] API keys never appear in SQLite or the frontend.

---

Status (2026-12-31): the rest of this phase is **deferred to a later version** by the owner.
OpenCode (ACP) is implemented and passed a live reject-and-resume test; Codex,
the sign-in terminal and API key management are not started.

## Phase 5 — Session workspace (Changes · History · Files · Logs)

**Goal:** see what a session did, without leaving Antro.

Git covers stage, commit, fetch, pull, push and a commit graph ([ADR 0008](adr/0008-git-from-the-app.md)).
There is no terminal (decided 2026-12-31).

**Work**
- **Changes:** repositories the session changed, each with all its uncommitted files; unified diff
  and per-file stats, stage/unstage, commit, fetch/pull/push.
- **Graph:** commit graph of all branches per repository with each commit's diff.
- **Files:** a side panel, not a tab: tree, search, read-only preview, drag or add a path into the
  message.
- **Logs:** structured `execution_events` stream, filters, follow-live, export.

Status (2026-12-31): Changes, Graph and Files are implemented and covered by core tests; they
have not been checked by hand in the desktop window. Logs is not started. Split diff and syntax
highlighting are not built.

**Exit gate**
- [ ] Changes, Graph and Logs render live data for a real session and match the Orbit style.
- [ ] Diff shows real edits; a dragged file lands in the message as its path.
- [ ] Logs show the session's typed events incl. permission requests.

---

## Phase 6 — Multi-repo sessions & worktrees (MVP completes here)

**Goal:** one task touching several repos, aggregated and committed per repo.

**Work**
- `session_repositories[]` (project/linked), attach/detach repos, per-repo worktrees.
- Per-agent multi-dir wiring: Claude `--add-dir`, OpenCode `additionalDirectories`, Codex
  `--add-dir`, Gemini `--include-directories`, Grok cwd/worktree.
- **Changes/History aggregation** across repos (grouped files, merged filterable history with one
  lane per repo).
- Capability matrix: show multi-repo only where the agent supports it.

Status (2026-12-31): attaching folders and per-session worktrees are implemented and covered by
core tests ([ADR 0009](adr/0009-worktrees.md)); not yet checked by hand. A merged multi-repo
history was skipped by choice. Codex and Gemini multi-dir wiring waits for those adapters.

**Exit gate**
- [ ] A single session edits 3 repos; Changes lists all 5 files grouped by repo with correct totals.
- [ ] History shows merged history + per-repo ahead/behind.
- [ ] Worktree creation is explicit; two sessions can work the same repo in separate worktrees.

**🏁 MVP = Phases 1–6.**

---

## Phase 7 — More agents & providers

**Goal:** breadth without core changes.

**Work**
- `GeminiAdapter` (Gemini CLI + Antigravity `agy`), `GrokAdapter` (Grok Build), via ACP/native.
- `OpenAiCompatibleAdapter` (base URL, key ref, model, headers, timeout, streaming).
- `CustomCliAdapter` (PTY fallback) + adapter authoring guide.
- Provider/model management polish; per-agent capability surfacing.

**Exit gate**
- [ ] Each new agent runs through the same UI with no core redesign.
- [ ] A custom OpenAI-compatible endpoint streams in the chat.
- [ ] Adding an adapter is documented and requires only adapter-layer code.

---

## Phase 8 — Remote machines, recovery, polish & packaging

Status (2026-12-31): remote machines work ([ADR 0010](adr/0010-remote-machines-over-ssh.md)),
tested end to end against a Docker server with a stand-in agent. Phase 7 was postponed by the
owner. Scheduled tasks are a later idea.

**Goal:** beyond-local execution and a shippable beta.

**Work**
- SSH machines: register, connect, run native CLIs remotely through the same adapter contract.
- Session recovery/restore; usage/token stats where available; advanced monitoring.
- Bidi chat polish + configurable chat fonts; virtualization for large transcripts/logs.
- Packaging: the other builds listed under "Builds (later)" below.
- Accessibility pass (focus, contrast, keyboard), reduced-motion, error/empty states.

**Exit gate**
- [ ] Run an agent on a remote machine from the local UI; states/approvals work identically.
- [ ] Sessions recover after app restart; no orphaned remote processes.
- [ ] Signed/packaged builds install and run on Linux and macOS; Windows runs them under WSL2.

### Builds (later)

Releases hold a `.deb`, an AppImage and `antrod` for x86_64, built by CI on Ubuntu 22.04
(2026-12-31). The rest was postponed by the owner.

- [x] Older Debian/Ubuntu: CI builds on Ubuntu 22.04 (not yet run).
- [ ] Fedora/openSUSE (`rpm`) and other distributions (AppImage, or a PKGBUILD for Arch).
- [ ] macOS: build and test on a Mac; find `claude`/`opencode` when started from Finder (short
      `PATH`); check several Claude accounts with the Keychain; sign and notarize.
- [ ] Windows: through WSL2 with the Linux build (untested). A native port is not planned.
- [x] CI that builds the packages for each tag (not yet run).

---

## Cross-cutting (every phase)

- Contract tests per adapter against recorded fixtures; pin minimum CLI versions; probe at startup.
- Never bypass permissions; never touch agent credentials; keep Orbit design intact.
- Keep `AntroEvent` the single UI contract; UI never imports agent-specific code.
- Update docs/ADRs when a decision changes; keep the roadmap gates honest.
