import { defineStore } from "pinia";
import { reactive } from "vue";

import { errorMessage, ipc } from "@/lib/ipc";
import type { SessionDetails, SessionTotals } from "@/types/models";

export interface Loaded {
    totals: SessionTotals | null;
    agent: SessionDetails | null;
    loading: boolean;
    error: string | null;
}

/** Asking the agent starts its CLI, so the last answer is shown while a new one is fetched. */
export const useDetailsStore = defineStore("details", () => {
    const sessions = reactive<Record<string, Loaded>>({});

    function entry(id: string): Loaded {
        sessions[id] ??= { totals: null, agent: null, loading: false, error: null };
        return sessions[id];
    }

    async function load(id: string) {
        const loaded = entry(id);
        ipc.sessionTotals(id)
            .then((totals) => (loaded.totals = totals))
            .catch(() => {});
        if (loaded.loading) return;
        loaded.loading = true;
        try {
            loaded.agent = await ipc.sessionDetails(id);
            loaded.error = null;
        } catch (err) {
            loaded.error = errorMessage(err);
        } finally {
            loaded.loading = false;
        }
    }

    return { entry, load };
});
