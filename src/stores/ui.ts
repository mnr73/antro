import { defineStore } from "pinia";
import { ref } from "vue";

import type { Project } from "@/types/models";

export type View = "dashboard" | "projects" | "sessions" | "machines" | "providers" | "settings";

export const useUiStore = defineStore("ui", () => {
    const view = ref<View>("dashboard");
    const paletteOpen = ref(false);
    /** `null` closed, `"new"` creating, otherwise the project being edited. */
    const projectForm = ref<Project | "new" | null>(null);

    return { view, paletteOpen, projectForm };
});
