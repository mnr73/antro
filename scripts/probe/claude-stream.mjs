#!/usr/bin/env node
// Dependency-free Claude Code headless streaming probe.
// Runs `claude -p <prompt> --output-format stream-json --verbose` and prints each JSONL event.
// Usage: node claude-stream.mjs ["prompt"]
// Verifies: typed init event (session_id, tools, model, permissionMode, apiKeySource),
//           streaming assistant events, and that auth stays with the CLI (apiKeySource).
import { spawn } from "node:child_process";

const prompt = process.argv[2] || "Reply with exactly: OK";
const args = ["-p", prompt, "--output-format", "stream-json", "--verbose", "--max-turns", "1"];
const child = spawn("claude", args, { stdio: ["ignore", "pipe", "pipe"] });
let buf = "";
child.stdout.on("data", (d) => {
  buf += d.toString();
  let i;
  while ((i = buf.indexOf("\n")) >= 0) {
    const line = buf.slice(0, i); buf = buf.slice(i + 1);
    if (!line.trim()) continue;
    try {
      const ev = JSON.parse(line);
      const t = ev.type + (ev.subtype ? "/" + ev.subtype : "");
      console.log("<<", t, JSON.stringify(ev).slice(0, 500));
    } catch { console.log("<< (non-json)", line.slice(0, 200)); }
  }
});
child.stderr.on("data", (d) => process.stderr.write("[stderr] " + d.toString().slice(0, 400)));
child.on("close", (code) => { console.log("exit", code); process.exit(code ?? 0); });
setTimeout(() => { console.error("TIMEOUT"); child.kill(); process.exit(1); }, 120000);
