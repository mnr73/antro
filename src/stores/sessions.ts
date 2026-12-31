import { defineStore } from "pinia";
import { computed, ref } from "vue";

import { errorMessage, ipc } from "@/lib/ipc";
import type { AntroEvent } from "@/types/events";
import type { NewSession, Session } from "@/types/models";

export const useSessionsStore = defineStore("sessions", () => {
    const sessions = ref<Session[]>([]);
    const error = ref<string | null>(null);
    /** Latest failure per session, shown in its chat. */
    const failures = ref<Record<string, string>>({});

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

    async function create(input: NewSession) {
        const session = await ipc.createSession(input);
        await load();
        if (session.warning) failures.value[session.id] = session.warning;
        return session;
    }

    async function send(id: string, text: string) {
        delete failures.value[id];
        await ipc.sendMessage(id, text);
    }

    const isBusy = (state: string) => state === "running" || state === "waiting_approval";

    async function remove(id: string) {
        await ipc.deleteSession(id);
        await load();
    }

    async function rename(id: string, title: string) {
        await ipc.renameSession(id, title);
        await load();
    }

    function apply(event: AntroEvent) {
        if (event.type === "log") {
            if (event.level === "error" && event.session_id) {
                failures.value[event.session_id] = event.message;
            }
            return;
        }
        if (event.type !== "session.status") return;
        const session = sessions.value.find((s) => s.id === event.session_id);
        if (!session) return;
        session.state = event.state;
        session.lastActivityAt = Date.now();
    }

    return {
        sessions,
        error,
        failures,
        running,
        waitingApproval,
        isBusy,
        load,
        create,
        send,
        remove,
        rename,
        apply,
    };
});
