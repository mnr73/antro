import { defineStore } from "pinia";
import { ref } from "vue";

import { ipc } from "@/lib/ipc";
import type { AntroEvent, Decision } from "@/types/events";
import type { PendingPermission } from "@/types/models";

export const usePermissionsStore = defineStore("permissions", () => {
    /** Unanswered requests across all sessions, oldest first. */
    const pending = ref<PendingPermission[]>([]);

    const forSession = (id: string) => pending.value.filter((p) => p.sessionId === id);

    function add(request: PendingPermission) {
        const known = pending.value.some(
            (p) => p.sessionId === request.sessionId && p.requestId === request.requestId,
        );
        if (!known) pending.value.push(request);
    }

    function drop(sessionId: string, requestId: string) {
        pending.value = pending.value.filter(
            (p) => p.sessionId !== sessionId || p.requestId !== requestId,
        );
    }

    function apply(event: AntroEvent) {
        if (event.type === "permission.request") {
            add({
                sessionId: event.session_id,
                requestId: event.request_id,
                tool: event.tool,
                input: event.input,
                description: event.description,
                sessionScope: event.session_scope,
            });
        } else if (event.type === "permission.resolved") {
            drop(event.session_id, event.request_id);
        }
    }

    /** Catches up after the window (re)loads. */
    async function load() {
        pending.value = [];
        for (const record of await ipc.pendingPermissions()) {
            add({ ...record, input: JSON.parse(record.input) });
        }
    }

    const respond = (request: PendingPermission, decision: Decision) =>
        ipc.respondPermission(request.sessionId, request.requestId, decision);

    return { pending, forSession, apply, load, respond };
});
