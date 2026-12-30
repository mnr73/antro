import { defineStore } from "pinia";
import { computed, ref } from "vue";

import { errorMessage, ipc } from "@/lib/ipc";
import type { AntroEvent } from "@/types/events";
import type { SessionSummary } from "@/types/models";

export const useSessionsStore = defineStore("sessions", () => {
    const sessions = ref<SessionSummary[]>([]);
    const error = ref<string | null>(null);

    const running = computed(() => sessions.value.filter((s) => s.state === "running").length);
    const waitingApproval = computed(() =>
        sessions.value.filter((s) => s.state === "waiting_approval"),
    );

    async function load() {
        try {
            sessions.value = await ipc.listSessions();
            error.value = null;
        } catch (err) {
            error.value = errorMessage(err);
        }
    }

    function apply(event: AntroEvent) {
        if (event.type !== "session.status") return;
        const session = sessions.value.find((s) => s.id === event.session_id);
        if (session) session.state = event.state;
    }

    return { sessions, error, running, waitingApproval, load, apply };
});
