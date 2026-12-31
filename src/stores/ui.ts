import { defineStore } from "pinia";
import { ref } from "vue";

import type { Project } from "@/types/models";

export type View =
    "dashboard" | "projects" | "sessions" | "chat" | "machines" | "providers" | "settings";

export type SettingsSection =
    "general" | "appearance" | "sounds" | "skills" | "providers" | "permissions";

export const useUiStore = defineStore("ui", () => {
    const view = ref<View>("dashboard");
    const paletteOpen = ref(false);
    const settingsSection = ref<SettingsSection>("general");
    /** The running core is older than this window and will be replaced when idle. */
    const coreOutdated = ref(false);
    /** `null` closed, `"new"` creating, otherwise the project being edited. */
    const projectForm = ref<Project | "new" | null>(null);

    const activeSessionId = ref<string | null>(null);
    /** `null` closed, otherwise the project to preselect (may be empty). */
    const newSessionFor = ref<string | null>(null);

    function openSession(id: string) {
        activeSessionId.value = id;
        view.value = "chat";
    }

    return {
        view,
        paletteOpen,
        settingsSection,
        coreOutdated,
        projectForm,
        activeSessionId,
        newSessionFor,
        openSession,
    };
});
