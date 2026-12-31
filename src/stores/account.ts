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

    const keys: Record<string, [string, string | null]> = {};

    function entry(agent: string, login: string | null = null): Account {
        const key = login ? `${agent}:${login}` : agent;
        keys[key] = [agent, login];
        accounts[key] ??= {
            report: null,
            usage: null,
            loading: false,
            error: null,
            fetchedAt: null,
        };
        return accounts[key];
    }

    /** Asking the CLI takes a few seconds, so reports are kept until refreshed. */
    async function load(agent: string, login: string | null = null, { force = false } = {}) {
        const account = entry(agent, login);
        if (account.loading || (account.report && !force)) return;
        account.loading = true;
        account.error = null;
        try {
            account.report = await ipc.agentAccount(agent, login);
            account.fetchedAt = Date.now();
        } catch (err) {
            account.error = errorMessage(err);
        } finally {
            account.loading = false;
        }
    }

    async function loadUsage(agent: string, login: string | null = null) {
        const account = entry(agent, login);
        try {
            account.usage = await ipc.agentUsage(agent, login);
        } catch (err) {
            account.error = errorMessage(err);
        }
    }

    /** A new core may report more than the old one did, so ask again. */
    function refreshAll() {
        for (const [key, account] of Object.entries(accounts)) {
            if (account.report) void load(...keys[key], { force: true });
        }
    }

    return { accounts, entry, load, loadUsage, refreshAll };
});
