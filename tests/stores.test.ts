import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it } from "vitest";

import { usageBadges } from "@/lib/badges";
import { formatCommand, formatTimeout } from "@/lib/command";
import { parseDiff } from "@/lib/diff";
import { textDirection } from "@/lib/direction";
import { folderName, relativeTime, revealControls, timeUntil } from "@/lib/format";
import { addCommits, newGraph, openEdges } from "@/lib/graph";
import { renderMarkdown } from "@/lib/markdown";
import { searchSkills, splitSkills, withSkills } from "@/lib/skills";
import { soundPicker } from "@/lib/sounds";
import { treeRows } from "@/lib/tree";
import { useChatStore } from "@/stores/chat";
import { useEventsStore } from "@/stores/events";
import { usePermissionsStore } from "@/stores/permissions";
import { useProjectsStore } from "@/stores/projects";
import { useSessionsStore } from "@/stores/sessions";

describe("stores", () => {
    beforeEach(() => setActivePinia(createPinia()));

    it("applies session.status events to the matching session", () => {
        const sessions = useSessionsStore();
        sessions.sessions = [
            {
                id: "s1",
                projectId: "p1",
                projectName: "Demo",
                title: "Task",
                agent: "claude",
                state: "running",
                model: null,
                nativeSessionId: null,
                cwd: "/a",
                createdAt: 0,
                lastActivityAt: 0,
            },
        ];
        useEventsStore().dispatch({
            type: "session.status",
            session_id: "s1",
            state: "waiting_approval",
            agent: "claude",
            model: null,
        });
        expect(sessions.waitingApproval).toHaveLength(1);
        expect(sessions.running).toBe(0);
    });

    it("reports a missing core instead of showing data", async () => {
        const projects = useProjectsStore();
        await projects.load();
        expect(projects.projects).toEqual([]);
        expect(projects.error).toContain("desktop app");
    });
});

describe("format", () => {
    it("shortens times and paths", () => {
        expect(relativeTime(0, 30_000)).toBe("now");
        expect(relativeTime(0, 5 * 60_000)).toBe("5m");
        expect(relativeTime(0, 3 * 3_600_000)).toBe("3h");
        expect(relativeTime(0, 50 * 3_600_000)).toBe("2d");
        expect(folderName("/a/b/app/")).toBe("app");
    });
});

describe("chat", () => {
    beforeEach(() => setActivePinia(createPinia()));

    it("builds a transcript from the event stream", () => {
        const chat = useChatStore();
        chat.transcripts.s1 = [];
        const events = useEventsStore();
        const base = { session_id: "s1", role: "assistant" as const, message_id: "m" };
        events.dispatch({ ...base, type: "message.delta", text_delta: "Hel" });
        events.dispatch({ ...base, type: "message.delta", text_delta: "lo" });
        events.dispatch({
            type: "tool.start",
            session_id: "s1",
            call_id: "c",
            name: "Bash",
            input: {},
        });
        events.dispatch({
            type: "tool.end",
            session_id: "s1",
            call_id: "c",
            status: "denied",
            output: "no",
        });
        events.dispatch({ ...base, type: "message.complete", content: "Hello!" });
        events.dispatch({
            ...base,
            session_id: "unopened",
            type: "message.complete",
            content: "x",
        });
        expect(chat.transcripts.s1).toMatchObject([
            { kind: "message", content: "Hello!" },
            { kind: "tool", status: "denied" },
        ]);
        expect(Object.keys(chat.transcripts)).toEqual(["s1"]);
    });
});

describe("markdown", () => {
    it("keeps mixed-direction text readable and code left to right", () => {
        const html = renderMarkdown("فایل `src/main.ts` را ببین\n\n```ts\nconst a = 1;\n```");
        expect(html).toContain('<p dir="rtl">');
        expect(html).toContain('<code dir="ltr">src/main.ts</code>');
        expect(html).toMatch(/<pre><code[^>]*dir="ltr"|<pre dir="ltr"/);
    });

    it("never emits agent-supplied HTML, images or script links", () => {
        const html = renderMarkdown(
            "<img src=x onerror=alert(1)> ![p](https://e.test/p.png) [a](javascript:alert(1))",
        );
        expect(html).not.toContain("<img");
        expect(html).not.toContain('href="javascript');
    });
});

describe("permissions", () => {
    beforeEach(() => setActivePinia(createPinia()));

    it("tracks open requests until they are resolved", () => {
        const events = useEventsStore();
        const store = usePermissionsStore();
        events.dispatch({
            type: "permission.request",
            session_id: "s1",
            request_id: "r",
            tool: "Bash",
            input: { command: "ls" },
            description: "",
            session_scope: null,
        });
        expect(store.forSession("s1")).toHaveLength(1);
        events.dispatch({
            type: "permission.resolved",
            session_id: "s1",
            request_id: "r",
            decision: "reject",
        });
        expect(store.pending).toEqual([]);
    });

    it("shows direction overrides instead of applying them", () => {
        expect(revealControls("rm \u202etxt.exe")).toBe("rm \\u202etxt.exe");
    });
});

describe("usage badges", () => {
    it("shows offers and limits that are close, and tolerates an older core", () => {
        const meter = (percent: number, severity: string) => ({
            label: "Week",
            percent,
            severity,
            resetsAt: null,
        });
        const report = {
            facts: [],
            meters: [meter(10, "normal"), meter(98, "critical")],
            breakdown: [],
            models: [],
            commands: [],
            unrecognised: [],
        };
        expect(usageBadges(report).map((b) => b.text)).toEqual(["Week: 98%"]);
        expect(usageBadges({ ...report, bonuses: ["promo credits"] })[0].tone).toBe("bonus");
    });
});

describe("sounds", () => {
    it("tells finished, question, approval and failure apart", () => {
        const pick = soundPicker();
        const status = (state: "running" | "idle" | "failed" | "stopped") =>
            pick({ type: "session.status", session_id: "s", state, agent: "claude", model: null });
        const say = (content: string) =>
            pick({
                type: "message.complete",
                session_id: "s",
                message_id: "m",
                role: "assistant",
                content,
            });
        status("running");
        say("Done.");
        expect(status("idle")).toBe("done");
        status("running");
        say("کامیت کنم؟");
        expect(status("idle")).toBe("question");
        status("running");
        expect(status("failed")).toBe("error");
        status("running");
        expect(status("stopped")).toBeNull();
        expect(status("idle")).toBeNull();
    });
});

describe("commands", () => {
    it("breaks steps onto lines without touching quoted text", () => {
        expect(formatCommand(`cd a && grep "x; y" f | head; ls`)).toBe(
            `cd a &&\n  grep "x; y" f |\n  head;\n  ls`,
        );
        for (const kept of ["cat <<EOF; x", "a\nb && c", "echo 'open; x", "ls # a; b"]) {
            expect(formatCommand(kept)).toBe(kept);
        }
        expect(formatTimeout(150_000)).toBe("2m 30s");
    });
});

describe("tables", () => {
    it("puts a Persian table on the right and leaves an English one", () => {
        const html = renderMarkdown("| نام | مقدار |\n|---|---|\n| الف | ۱ |");
        expect(html).toContain('<div class="table-wrap" dir="rtl"><table dir="rtl">');
        expect(renderMarkdown("| a |\n|---|\n| b |")).toContain('class="table-wrap" dir="ltr"');
    });
});

describe("direction", () => {
    it("treats Persian with English terms as right to left", () => {
        expect(textDirection("Antro یک workspace برای agentهاست.")).toBe("rtl");
        expect(textDirection("Run the tests, then commit.")).toBe("ltr");
        expect(textDirection("The Persian word سلام means hello in this long sentence.")).toBe(
            "ltr",
        );
        expect(renderMarkdown("- فارسی\n- English")).toContain('<li dir="ltr">');
    });
});

describe("limits", () => {
    it("says how long until a reset", () => {
        const now = Date.parse("2026-12-30T10:00:00Z");
        expect(timeUntil("2026-12-30T10:20:00Z", now)).toBe("in 20m");
        expect(timeUntil("2026-12-30T13:05:00Z", now)).toBe("in 3h 5m");
        expect(timeUntil("2027-01-01T14:00:00Z", now)).toBe("in 2d 4h");
        expect(timeUntil("2026-12-30T09:00:00Z", now)).toBe("now");
    });
});

describe("workspace helpers", () => {
    it("numbers both sides of a diff and keeps header-like lines inside a hunk", () => {
        const rows = parseDiff(
            "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n same\n--- gone\n+new\n",
        );
        expect(rows.map((r) => [r.kind, r.text, r.old, r.new])).toEqual([
            ["file", "x", null, null],
            ["hunk", "@@ -1,2 +1,2 @@", null, null],
            ["same", "same", 1, 1],
            ["del", "-- gone", 2, null],
            ["add", "new", null, 2],
        ]);
    });

    it("shows only what open folders hold", () => {
        const folders: Record<string, { name: string; dir: boolean }[]> = {
            "": [
                { name: "src", dir: true },
                { name: "a.txt", dir: false },
            ],
            src: [{ name: "main.ts", dir: false }],
        };
        const rows = (open: string[]) =>
            treeRows(
                (p) => folders[p],
                (p) => open.includes(p),
            ).map((r) => [r.path, r.depth]);
        expect(rows([])).toEqual([
            ["src", 0],
            ["a.txt", 0],
        ]);
        expect(rows(["src"])).toEqual([
            ["src", 0],
            ["src/main.ts", 1],
            ["a.txt", 0],
        ]);
    });

    it("gives a merged branch its own lane and closes it at the fork", () => {
        const graph = newGraph();
        addCommits(graph, [
            { hash: "m", parents: ["a", "b"] },
            { hash: "a", parents: ["c"] },
            { hash: "b", parents: ["c"] },
            { hash: "c", parents: [] },
        ]);
        expect(graph.graph.nodes.map((n) => n.lane)).toEqual([0, 0, 1, 0]);
        expect(graph.graph.width).toBe(2);
        expect(graph.graph.edges).toHaveLength(4);
        expect(openEdges(graph)).toEqual([]);
    });
});

describe("skill requests", () => {
    it("are added to a message and taken apart again", () => {
        const sent = withSkills("do it", ["/s/a/SKILL.md", "/s/b/SKILL.md"]);
        expect(splitSkills(sent)).toEqual({
            text: "do it",
            paths: ["/s/a/SKILL.md", "/s/b/SKILL.md"],
            directories: [],
        });
        expect(withSkills("do it", [])).toBe("do it");
        expect(splitSkills("do it")).toEqual({ text: "do it", paths: [], directories: [] });

        const listed = withSkills("do it", ["/s/a/SKILL.md"], ["~/skills"]);
        expect(listed).toContain("- ~/skills");
        expect(splitSkills(listed)).toEqual({
            text: "do it",
            paths: ["/s/a/SKILL.md"],
            directories: ["~/skills"],
        });
    });
});

describe("skill search", () => {
    const skill = (name: string, description = "", folder = name) => ({
        name,
        description,
        path: `/home/u/skills/${folder}/SKILL.md`,
    });
    const all = [
        skill("guides", "How to build a release"),
        skill("ui-ux-pro", "Interfaces"),
        skill("frontend-design", "Better UI and UX"),
        skill("notes", "", "writing/notes"),
    ];
    const names = (query: string) => searchSkills(all, query).map((s) => s.name);

    it("matches every word in any order, the name before the description", () => {
        expect(names("ui ux").slice(0, 2)).toEqual(["ui-ux-pro", "frontend-design"]);
        expect(names("ux UI")[0]).toBe("ui-ux-pro");
    });

    it("looks in the description and the path, and forgives left out letters", () => {
        expect(names("release")).toEqual(["guides"]);
        expect(names("writing")).toEqual(["notes"]);
        expect(names("dsgn")).toEqual(["frontend-design"]);
        expect(names("zzz")).toEqual([]);
        expect(names("")).toHaveLength(4);
    });
});
