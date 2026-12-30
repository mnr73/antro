#!/usr/bin/env node
// Dependency-free ACP v1 handshake probe.
// Spawns an ACP agent over stdio, sends `initialize` then `session/new`, prints the replies.
// Usage: node acp-handshake.mjs <command> [args...]
//   node acp-handshake.mjs opencode acp
//   node acp-handshake.mjs gemini --acp
//   node acp-handshake.mjs agy acp
// Verifies: structured sessions, capabilities (resume/fork/additionalDirectories), authMethods.
import { spawn } from "node:child_process";

const [cmd, ...args] = process.argv.slice(2);
if (!cmd) { console.error("usage: node acp-handshake.mjs <command> [args...]"); process.exit(2); }

const child = spawn(cmd, args.length ? args : ["acp"], { stdio: ["pipe", "pipe", "pipe"] });
let buf = "";
const send = (obj) => child.stdin.write(JSON.stringify(obj) + "\n");
const done = (code) => { try { child.kill(); } catch {} process.exit(code); };

child.stdout.on("data", (d) => {
  buf += d.toString();
  let i;
  while ((i = buf.indexOf("\n")) >= 0) {
    const line = buf.slice(0, i); buf = buf.slice(i + 1);
    if (!line.trim()) continue;
    let msg; try { msg = JSON.parse(line); } catch { console.log("<< (non-json)", line.slice(0, 200)); continue; }
    console.log("<<", JSON.stringify(msg));
    if (msg.id === 1) {
      send({ jsonrpc: "2.0", id: 2, method: "session/new", params: { cwd: process.cwd(), mcpServers: [] } });
    }
    if (msg.id === 2) { console.log("SESSION_OK"); done(0); }
  }
});
child.stderr.on("data", (d) => process.stderr.write("[stderr] " + d.toString().slice(0, 400)));
child.on("error", (e) => { console.error("spawn error:", e.message); done(1); });

send({
  jsonrpc: "2.0", id: 1, method: "initialize",
  params: { protocolVersion: 1, clientCapabilities: { fs: { readTextFile: false, writeTextFile: false }, terminal: false } },
});
setTimeout(() => { console.error("TIMEOUT"); done(1); }, 20000);
