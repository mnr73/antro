# ADR 0004 — Multi-repo sessions; aggregate changes/git, commit per repo

- **Status:** accepted
- **Date:** 2026-12-30

## Context
A single task given to an agent often changes more than one repository. A session scoped to one
repo/worktree (as the original spec assumed) is not useful for such tasks. Agents support extra
directories: Claude `--add-dir`, OpenCode ACP `additionalDirectories`, Codex `--add-dir`, Gemini
`--include-directories`, Grok cwd/worktree.

## Decision
- A session has a **repository set**: `session_repositories[]` with role `project` (the primary
  repo) or `linked`, each with path + branch/worktree.
- **Changes** and **Git** aggregate every repo the session touched: grouped file lists, per-repo
  and total stats, merged filterable history with one graph lane per repo, per-repo sync/stash.
- **Commits are created per repository** (Git cannot commit across repos). The commit action names
  the target repo; an optional "Commit all" performs N separate commits.
- Multi-repo UI is shown only where the selected agent's capabilities support it.

## Consequences
- Matches real multi-repo tasks; the Git/Changes tabs become session-scoped, not repo-scoped.
- Data model adds `session_repositories`; git service must aggregate across repos.
- Per-repo commit keeps history clean and avoids implying a cross-repo atomic commit.
