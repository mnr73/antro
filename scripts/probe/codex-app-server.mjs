#!/usr/bin/env node
// Dependency-free probe of `codex app-server` (JSON-RPC over stdio). Calls a model: uses a little quota.
// In an empty temporary folder it runs two turns: the first approval is declined, the second accepted.
// Usage: node codex-app-server.mjs [out.jsonl]
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";

const cwd = mkdtempSync(join(tmpdir(), "antro-codex-turn-"));
const child = spawn("codex", ["app-server"], { cwd, stdio: ["pipe", "pipe", "ignore"] });
const log = [];
const scrub = (line) => line.replaceAll(cwd, "/work").replaceAll(homedir(), "~");
const record = (dir, msg) => log.push(scrub(JSON.stringify({ dir, msg })));
const send = (msg) => (record(">", msg), child.stdin.write(JSON.stringify(msg) + "\n"));
const pending = new Map();
let id = 0, buf = "", decision = "decline", turnDone;
const request = (method, params) =>
    new Promise((resolve, reject) => {
        pending.set(++id, { resolve, reject });
        send({ id, method, params });
    });

child.stdout.on("data", (data) => {
    buf += data;
    for (let i; (i = buf.indexOf("\n")) >= 0; buf = buf.slice(i + 1)) {
        const msg = JSON.parse(buf.slice(0, i));
        // the account's details have no place in a recorded fixture
        if (/^(account|remoteControl|skills|mcpServer)\//.test(msg.method ?? "")) continue;
        record("<", msg);
        if (msg.method && msg.id !== undefined) {
            console.log("request:", msg.method, "->", decision);
            if (msg.method.endsWith("requestApproval")) send({ id: msg.id, result: { decision } });
            else send({ id: msg.id, error: { code: -32601, message: "not supported" } });
        } else if (msg.id !== undefined) {
            const p = pending.get(msg.id);
            msg.error ? p.reject(new Error(JSON.stringify(msg.error))) : p.resolve(msg.result);
        } else if (msg.method === "turn/completed") turnDone(msg.params.turn);
    }
});

async function turn(threadId, text) {
    const done = new Promise((resolve) => (turnDone = resolve));
    await request("turn/start", { threadId, input: [{ type: "text", text }] });
    const result = await done;
    console.log("turn:", result.status, result.error?.message ?? "");
}

const timer = setTimeout(() => finish("TIMEOUT"), 150000);
function finish(error) {
    clearTimeout(timer);
    if (process.argv[2]) writeFileSync(process.argv[2], log.join("\n") + "\n");
    child.kill();
    if (error) console.error(error);
    process.exit(error ? 1 : 0);
}

try {
    await request("initialize", { clientInfo: { name: "antro", title: "Antro", version: "0.1.0" } });
    send({ method: "initialized" });
    const { thread, model } = await request("thread/start", { cwd, approvalPolicy: "untrusted", sandbox: "workspace-write" });
    console.log("thread:", thread.id, "model:", model);
    await turn(thread.id, "Run the shell command `touch declined.txt`. If it is not allowed, stop and say so.");
    console.log("declined.txt exists:", existsSync(join(cwd, "declined.txt")));
    decision = "accept";
    await turn(thread.id, "Using the apply_patch tool, not a shell command, create the file accepted.txt containing the word ok. Then run `touch second.txt`.");
    const file = join(cwd, "accepted.txt");
    console.log("accepted.txt:", existsSync(file) ? JSON.stringify(readFileSync(file, "utf8")) : "missing");
    finish();
} catch (error) {
    finish(error.message);
}
