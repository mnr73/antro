<p align="center"><img src="src-tauri/icons/128x128.png" width="96" alt="Antro"></p>

# Antro

A desktop workspace for AI coding agents: chat first, not terminal first.

Antro runs the official **Claude Code**, **OpenCode** and **Codex** CLIs and gives them one window: chat,
approvals, changes, git history, files and usage. Agents keep working when the window is closed,
on your computer or on a server you reach over SSH.

| | |
| --- | --- |
| Documentation | https://mnr73.github.io/antro/ |
| Install | `curl -fsSL https://mnr73.github.io/antro/install.sh \| sh` |
| Releases | https://github.com/mnr73/antro/releases |

## Install

Linux, x86_64. Ubuntu 22.04 or newer and Debian 12 or newer get a `.deb`; other distributions
get an AppImage.

```sh
curl -fsSL https://mnr73.github.io/antro/install.sh | sh
```

You also need at least one agent CLI, installed and signed in:
[Claude Code](https://code.claude.com/docs) 2.1.358+, [OpenCode](https://opencode.ai) 2.7.0+ or
[Codex](https://developers.openai.com/codex) 0.180.0+.

**Update:** *Settings → General → Update and restart*, or run the same command again.

**Windows:** run it inside WSL2 (not tested yet). **macOS:** not built yet.

### On a server

On the server:

```sh
curl -fsSL https://mnr73.github.io/antro/install.sh | sh -s -- --server
```

Sign in to the agents there, then add the server under **Machines** in Antro on your computer.
Antro connects with your own `ssh`; it opens no port and stores no key.
See [running it on a server](https://mnr73.github.io/antro/server/).

## What it does

- Chat with streaming answers, tool cards, stop and resume, and right-to-left text (Persian,
  Arabic) mixed with code
- Approval cards that say what a command does; per session *Ask*, *Auto edits*, *Auto* or
  *Approve all*. Permission-skipping flags are never passed
- Model and effort per session; several Claude accounts (personal and work)
- **Details**: context window usage, MCP servers, memory files, skills, tokens
- **Changes** and **Graph**: diffs, stage, commit, fetch, pull, push across every repository a
  session touched
- File panel with search; attach extra folders; work in a git worktree per session
- Import and continue conversations started in Claude Code's terminal
- Skill folders, sounds, light and dark themes
- [Skills](skills/) that let an agent change Antro's sounds and appearance or set up a server

## Principles

- **Native engines.** Antro does not reimplement agent loops or tools
  ([ADR 0001](docs/adr/0001-native-cli-engines.md)).
- **Sign-in stays with the CLI.** Antro never reads or copies subscription tokens
  ([ADR 0003](docs/adr/0003-auth-owned-by-cli.md)).
- **No bypassing permissions.** The agent enforces them
  ([ADR 0007](docs/adr/0007-approval-modes.md)).
- **No telemetry.** Antro itself only contacts GitHub, to look for updates.

## Build from source

Needs Node 24, pnpm 12, Rust 1.94+ and, on Debian/Ubuntu:

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libdbus-1-dev librsvg2-dev build-essential
```

```sh
pnpm install
pnpm tauri dev                  # run
pnpm tauri build --bundles deb  # package
```

Checks are listed in [CONTRIBUTING.md](CONTRIBUTING.md). Design and decisions are in
[`docs/`](docs/), what is planned in [`docs/roadmap.md`](docs/roadmap.md).

## License

[MIT](LICENSE)
