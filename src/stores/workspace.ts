import { defineStore } from "pinia";
import { reactive } from "vue";

import { errorMessage, ipc } from "@/lib/ipc";
import type { Repo } from "@/types/models";

export interface Workspace {
    repos: Repo[] | null;
    loading: boolean;
    error: string | null;
}

/** The repositories each session changed. Read from disk, so it is asked again, not tracked. */
export const useWorkspaceStore = defineStore("workspace", () => {
    const sessions = reactive<Record<string, Workspace>>({});

    function entry(id: string): Workspace {
        sessions[id] ??= { repos: null, loading: false, error: null };
        return sessions[id];
    }

    async function load(id: string) {
        const workspace = entry(id);
        if (workspace.loading) return;
        workspace.loading = true;
        try {
            workspace.repos = await ipc.sessionRepos(id);
            workspace.error = null;
        } catch (err) {
            workspace.error = errorMessage(err);
        } finally {
            workspace.loading = false;
        }
    }

    /** Commit messages being written, by repository, so changing tabs loses nothing. */
    const messages = reactive<Record<string, string>>({});

    return { sessions, messages, entry, load };
});
