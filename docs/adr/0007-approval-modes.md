# ADR 0007: approval modes

Date: 2026-12-31. Status: accepted (asked for by the owner).

Per session, `ask` (default), `edits`, `auto` or `all`.

`edits` and `auto` are Claude Code's own `acceptEdits` and `auto` modes: the agent decides. `all`
keeps the agent asking and has Antro answer "allow once" to each request, recorded as `allow_auto`.
The agent's deny rules still apply. No permission-skipping flag is ever passed.

`all` removes the human check, which narrows the "never bypass" rule in AGENTS.md to: never by
default, never silently. It is chosen per session, stays visible above the chat, and is logged.
