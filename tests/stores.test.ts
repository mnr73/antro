import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it } from "vitest";

import { folderName, relativeTime } from "@/lib/format";
import { useEventsStore } from "@/stores/events";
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
