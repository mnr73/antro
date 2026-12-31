# ADR 0008 — Git actions from the app

Date: 2026-12-31. Status: accepted.

## Decision

Antro can stage, unstage, commit, fetch, pull and push, and draws a commit graph. This replaces
the read-only decision made earlier the same day.

- Every write is an explicit click; Antro never runs one on its own.
- Git runs with the user's configuration, hooks and credential helpers. Antro handles no
  credentials, and a terminal password prompt is disabled.
- Pull is fast-forward only. Push is never forced; a branch without an upstream is published to
  `origin` or the only remote.
- Not offered: merge, rebase, reset, discard, branch switching, stashes, hunk staging.

## Consequences

Conflicts and history surgery stay in a terminal or with the agent. The graph layout is adapted
from DockDuck (MIT, same author).
