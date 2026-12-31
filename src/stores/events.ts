import { defineStore } from "pinia";
import { ref } from "vue";

import { onAntroEvent } from "@/lib/ipc";
import { audio, play, soundPicker } from "@/lib/sounds";
import type { AntroEvent } from "@/types/events";

import { useChatStore } from "./chat";
import { usePermissionsStore } from "./permissions";
import { useSessionsStore } from "./sessions";

export const useEventsStore = defineStore("events", () => {
    const lastLog = ref<Extract<AntroEvent, { type: "log" }> | null>(null);

    const pick = soundPicker();

    function dispatch(event: AntroEvent) {
        const sound = pick(event);
        if (sound) play(sound);
        if (event.type === "log") lastLog.value = event;
        useSessionsStore().apply(event);
        useChatStore().apply(event);
        usePermissionsStore().apply(event);
    }

    let subscription: Promise<void> | null = null;
    function start() {
        // Unlock audio on the first interaction, before anything needs to be heard.
        window.addEventListener?.("pointerdown", () => audio(), { once: true });
        subscription ??= onAntroEvent(dispatch);
        return subscription;
    }

    return { lastLog, dispatch, start };
});
