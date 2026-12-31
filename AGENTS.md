# AGENTS.md — working on Antro

Instructions for AI coding agents (and humans) working in this repo.

## Read first
1. [`README.md`](README.md) — what Antro is and the two non-negotiable principles.
2. [`docs/roadmap.md`](docs/roadmap.md) — the current phase and its **exit gate**. Work only on
   the active phase; do not skip gates.
3. [`docs/architecture.md`](docs/architecture.md) — layers, `AntroEvent`, adapter trait.
4. [`docs/design/design-system.md`](docs/design/design-system.md) — the Orbit tokens/rules.
5. The relevant [ADR](docs/adr/) before changing a decision.

## Hard rules
- **Never bypass an agent's permission mechanism.** Approvals go to the UI and back to the agent;
  the agent enforces. No `--dangerously-skip-permissions` / `--yolo` defaults. A user may set one session
  to approve everything (ADR 0007): never by default, always visible, always logged.
- **Never touch agent credentials.** No reading/copying/reusing subscription tokens, no OAuth
  reimplementation, no proxying subscription creds. Auth is owned by the official CLI (ADR 0003).
- **The UI is a pure consumer of `AntroEvent`.** UI code never imports agent-specific logic or
  spawns CLIs directly.
- **Keep Orbit intact.** Use the design tokens; thin dividers not card-soup; coral only for
  warnings/approvals; SVG icons not emoji; English UI, bidi-correct chat.
- **Multi-repo:** changes/git aggregate all session repos; commits are per repo (ADR 0004).
- Pin minimum CLI versions; probe capabilities at startup; add contract tests with recorded
  fixtures for every adapter. Treat empty headless output as failure.

## Conventions
- Rust: `cargo fmt` + `clippy -D warnings`; errors typed, no unwrap in core paths.
- TS/Vue: `<script setup lang="ts">`, Composition API, Pinia stores per domain; strict TS.
- Commits: conventional commits (`feat:`, `fix:`, `docs:`, `chore:`), small and phase-scoped.
- Update docs/ADRs when a decision changes; keep roadmap gates honest (check the box only when
  the criterion objectively passes).
- Linux is the primary dev/test platform.

## Probes
[`scripts/probe/`](scripts/probe/) contains dependency-free scripts to verify agent interfaces.
Run them before building an adapter; record results in `docs/feasibility.md`.
