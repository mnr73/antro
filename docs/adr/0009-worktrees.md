# ADR 0009 — Attached folders and session worktrees

Date: 2026-12-31. Status: accepted.

## Decision

- A session may have folders attached beyond its own. Agents get them through their own option
  (Claude Code `--add-dir`, OpenCode `additionalDirectories`).
- Any of these repositories may be checked out as a worktree on branch `antro/<session>`, under
  Antro's data folder. Worktrees are asked for, never made silently.
- Ignored files to copy and a setup command are typed by the user and remembered per folder. The
  command runs with the user's own shell and environment.
- Removing a worktree never discards work: deleting or detaching is refused while it has
  uncommitted changes (copies identical to the original do not count). Its branch is kept unless
  git finds it merged.

## Consequences

A worktree starts from the last commit. Ignored build output is lost with it. Merging the branch
back is done with git or by the agent; Antro does not merge.
