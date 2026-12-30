import { defineStore } from "pinia";
import { ref } from "vue";

import { errorMessage, ipc } from "@/lib/ipc";
import type { Project, ProjectInput } from "@/types/models";

export const useProjectsStore = defineStore("projects", () => {
    const projects = ref<Project[]>([]);
    const loading = ref(false);
    const error = ref<string | null>(null);

    async function load() {
        loading.value = true;
        try {
            projects.value = await ipc.listProjects();
            error.value = null;
        } catch (err) {
            error.value = errorMessage(err);
        } finally {
            loading.value = false;
        }
    }

    /** Errors propagate so the form can show them next to the input. */
    async function save(input: ProjectInput, id?: string) {
        const saved = id ? await ipc.updateProject(id, input) : await ipc.createProject(input);
        await load();
        return saved;
    }

    async function remove(id: string) {
        await ipc.deleteProject(id);
        await load();
    }

    return { projects, loading, error, load, save, remove };
});
