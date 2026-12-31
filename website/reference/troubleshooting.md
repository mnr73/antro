# Troubleshooting

**An agent says "Not installed".** Check `claude --version`, `opencode --version` or `codex --version` in a
terminal. Desktop launchers can have a shorter `PATH` than your shell; Claude Code and Codex are also
looked for in `~/.local/bin` and OpenCode in its own install folder.

**"Update required".** Antro needs Claude Code 2.1.358+, OpenCode 2.7.0+ or Codex 0.180.0+.

**"Connected, but antrod is not installed there".** Run the
[server install](/server/) as the same user you connect with.

**A server answers "the core has no … call".** The server is older than the app. Update it.

**Changes to the core do not take effect after an update.** The old core waits until its agents
are idle. **Settings → General** restarts it now (and stops them).

**The AppImage does not start.** It needs FUSE.

Anything else: [open an issue](https://github.com/mnr73/antro/issues).
