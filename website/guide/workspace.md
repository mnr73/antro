# Changes, files and details

## Details

How full the context window is and what fills it, the session's status, the account, MCP servers,
memory files, skills and tokens. Asking the agent takes a few seconds and starts no model turn.
For Claude Code it runs a short-lived CLI process with the session's settings, so session-start
hooks run.

## Changes

Every repository the session changed, each with all of its uncommitted files and their diffs.
You can stage, unstage, commit, fetch, pull and push. Pull is fast-forward only and push is never
forced. Merge, rebase and reset are left to the terminal or the agent.

## Graph

The commit graph of all branches, with each commit's diff.

## Files, folders and skills

The buttons at the right of the tab bar open side panels:

- **Files:** tree, search and read-only preview. `Ctrl`+click or drag to add a path to the message.
- **Folders:** attach more folders to the session.
- **Used skills:** which skills the session read or wrote.

## Worktrees

A session can work in its own git worktree on a branch `antro/<session>`, so two sessions do not
trip over each other. You may name ignored files to copy (such as `.env`) and a setup command.
A worktree with uncommitted changes is never removed.
