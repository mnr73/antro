import { defineStore } from "pinia";
import { ref } from "vue";

import { ipc } from "@/lib/ipc";
import type { Login } from "@/types/models";

/** Extra sign-ins. The CLI's own default one is not listed; it is `null` everywhere. */
export const useLoginsStore = defineStore("logins", () => {
    const logins = ref<Login[]>([]);

    async function load() {
        // An older core has no such call; there are then no extra accounts to show.
        logins.value = await ipc.listAccounts().catch(() => []);
    }

    const forAgent = (agent: string) => logins.value.filter((l) => l.agent === agent);

    /** `null` when there is only the default sign-in, so nothing needs saying. */
    function label(agent: string, id: string | null | undefined) {
        if (forAgent(agent).length === 0) return null;
        return logins.value.find((l) => l.id === id)?.name ?? "Default account";
    }

    return { logins, load, forAgent, label };
});
