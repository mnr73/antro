import { defineStore } from "pinia";
import { ref } from "vue";

import { errorMessage, ipc } from "@/lib/ipc";
import type { AgentInfo } from "@/types/models";

export const useAgentsStore = defineStore("agents", () => {
    const agents = ref<AgentInfo[]>([]);
    const error = ref<string | null>(null);

    async function load() {
        try {
            agents.value = await ipc.listAgents();
            error.value = null;
        } catch (err) {
            error.value = errorMessage(err);
        }
    }

    const byId = (id: string) => agents.value.find((a) => a.id === id);

    return { agents, error, load, byId };
});
