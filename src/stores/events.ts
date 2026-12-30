import { defineStore } from "pinia";
import { ref } from "vue";

import { onAntroEvent } from "@/lib/ipc";
import type { AntroEvent } from "@/types/events";

import { useChatStore } from "./chat";
import { usePermissionsStore } from "./permissions";
import { useSessionsStore } from "./sessions";

export const useEventsStore = defineStore("events", () => {
    const lastLog = ref<Extract<AntroEvent, { type: "log" }> | null>(null);

    function dispatch(event: AntroEvent) {
        if (event.type === "log") lastLog.value = event;
        useSessionsStore().apply(event);
        useChatStore().apply(event);
        usePermissionsStore().apply(event);
    }

    let subscription: Promise<void> | null = null;
    function start() {
        subscription ??= onAntroEvent(dispatch);
        return subscription;
    }

    return { lastLog, dispatch, start };
});
