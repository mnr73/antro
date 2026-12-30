import { defineStore } from "pinia";
import { reactive } from "vue";

import { errorMessage, ipc } from "@/lib/ipc";
import type { AccountReport, UsageSummary } from "@/types/models";

export interface Account {
    report: AccountReport | null;
    usage: UsageSummary | null;
    loading: boolean;
    error: string | null;
    fetchedAt: number | null;
}

export const useAccountStore = defineStore("account", () => {
    const accounts = reactive<Record<string, Account>>({});

    function entry(agent: string): Account {
        accounts[agent] ??= {
            report: null,
            usage: null,
            loading: false,
            error: null,
            fetchedAt: null,
        };
        return accounts[agent];
    }

    /** Asking the CLI takes a few seconds, so reports are kept until refreshed. */
    async function load(agent: string, { force = false } = {}) {
        const account = entry(agent);
        if (account.loading || (account.report && !force)) return;
        account.loading = true;
        account.error = null;
        try {
            account.report = await ipc.agentAccount(agent);
            account.fetchedAt = Date.now();
        } catch (err) {
            account.error = errorMessage(err);
        } finally {
            account.loading = false;
        }
    }

    async function loadUsage(agent: string) {
        const account = entry(agent);
        try {
            account.usage = await ipc.agentUsage(agent);
        } catch (err) {
            account.error = errorMessage(err);
        }
    }

    return { accounts, entry, load, loadUsage };
});
