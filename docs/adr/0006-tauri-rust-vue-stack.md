# ADR 0006 — Tauri 2 + Rust core + Vue 3 stack

- **Status:** accepted
- **Date:** 2026-12-30

## Context
Antro is a local-first desktop app that supervises child processes (agent CLIs), PTYs, git and
SQLite, and renders a rich chat/diff/terminal UI. It must run on Linux (first), macOS and Windows.

## Decision
- **Tauri 2** for the desktop shell (small binary, native webview, Rust backend).
- **Rust core** for process supervision, adapters, git, files, PTY (portable-pty), SQLite (sqlx),
  OS secrets (keyring), settings and the event bus.
- **Vue 3 + TypeScript + Tailwind + shadcn-vue + Pinia** for the UI; Monaco/CodeMirror for
  code/diff; xterm.js for the terminal.
- IPC via Tauri commands + a typed `AntroEvent` stream.

## Consequences
- Rust gives safe, reliable process/PTY/git handling; the UI stays a thin event consumer.
- Linux-first is well supported (webkit2gtk-4.1 present on the dev machine); Windows uses ConPTY
  via portable-pty; macOS packaging/notarization is a later phase.
- Matches the original AgentDesk spec's stack, so the design and spec carry over directly.
