# Probe scripts

Dependency-free scripts (Node ≥ 20) to verify an agent's official structured interface before
building its adapter. Run them, then record the outcome in [`docs/feasibility.md`](../../docs/feasibility.md).

| Script | What it verifies | Example |
|---|---|---|
| `acp-handshake.mjs` | ACP v1 `initialize` + `session/new`: capabilities, authMethods, sessionId | `node acp-handshake.mjs opencode acp` |
| `codex-app-server.mjs` | Codex app server: two turns, one approval declined and one accepted | `node codex-app-server.mjs out.jsonl` |
| `claude-stream.mjs` | Claude headless `stream-json`: typed `init` event, streaming, CLI-owned auth | `node claude-stream.mjs "Reply with exactly: OK"` |

Other agents to probe in Phase 0 (install first):

```bash
# Gemini / Antigravity — ACP or stream-json
node acp-handshake.mjs gemini --acp
node acp-handshake.mjs agy acp
gemini -p "Reply with exactly: OK" --output-format stream-json
# Grok Build — headless / ACP agent mode
grok -p "Reply with exactly: OK" --output-format streaming-json
```

Captured outputs from the dev machine live in [`results/`](results/).

Notes:
- Probes that call a model consume a small amount of quota; ACP `initialize`/`session/new` and
  `--help` do not.
- A headless run that exits `0` with **empty** output usually hit an unanswerable permission
  prompt — treat it as failure, not success.
