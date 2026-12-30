# ADR 0001 — Native CLI/SDK engines, unified UX

- **Status:** accepted
- **Date:** 2026-12-30

## Context
Antro must manage many AI coding agents. Reimplementing their agent loops, tool execution,
context management and auth would duplicate fast-moving vendor work, drift from official
behaviour, and create compliance risk.

## Decision
Use each agent's **official CLI / SDK / supported interface** as the execution engine. Antro
builds a unified experience (projects, sessions, chat, tools, approvals, git, logs) around them
and never reimplements their internals. Provider-specific capabilities remain reachable via
capability discovery.

## Consequences
- Antro's value is orchestration + UX, not a new agent.
- We depend on vendor interfaces; mitigate with version pinning, capability probes and contract
  tests (see feasibility §7).
- Adding an agent = adding an adapter, not changing the core.
