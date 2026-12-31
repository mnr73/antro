<script setup lang="ts">
import { computed, onMounted, ref } from "vue";

import Button from "@/components/ui/Button.vue";
import { agentIdentity } from "@/lib/agents";
import { textDirection } from "@/lib/direction";
import { relativeTime } from "@/lib/format";
import { errorMessage, ipc } from "@/lib/ipc";
import { useLoginsStore } from "@/stores/logins";
import { useProjectsStore } from "@/stores/projects";
import { useSessionsStore } from "@/stores/sessions";
import { useUiStore } from "@/stores/ui";
import type { TerminalSession } from "@/types/models";

const sessions = useSessionsStore();
const projects = useProjectsStore();
const ui = useUiStore();
const logins = useLoginsStore();
const found = ref<TerminalSession[]>([]);
const error = ref<string | null>(null);
const loading = ref(true);
const opening = ref<string | null>(null);
const filter = ref("");

const shown = computed(() => {
    const needle = filter.value.trim().toLowerCase();
    return found.value.filter((s) => `${s.title} ${s.cwd}`.toLowerCase().includes(needle));
});

onMounted(async () => {
    try {
        found.value = await ipc.terminalSessions();
    } catch (err) {
        error.value = errorMessage(err);
    } finally {
        loading.value = false;
    }
});

async function open(item: TerminalSession) {
    opening.value = item.nativeId;
    error.value = null;
    try {
        const session = await ipc.importSession(item.agent, item.nativeId);
        await Promise.all([sessions.load(), projects.load()]);
        ui.openSession(session.id);
    } catch (err) {
        error.value = errorMessage(err);
    } finally {
        opening.value = null;
    }
}
</script>

<template>
    <section class="border-line mt-6 border-t pt-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
            <div>
                <h2 class="text-ink font-semibold">From the terminal</h2>
                <p class="text-mut mt-1 text-[12px]">
                    Opening one continues the same conversation, not a copy.
                </p>
            </div>
            <input
                v-if="found.length > 5"
                v-model="filter"
                type="search"
                aria-label="Filter terminal sessions"
                placeholder="Filter by title or folder…"
                class="border-line bg-panel-2 text-ink rounded-lg border px-3 py-1.5 text-[12px]"
            />
        </div>
        <p v-if="error" role="alert" class="text-warn mt-2">{{ error }}</p>
        <p v-if="loading" role="status" class="text-mut mt-3">Looking for sessions…</p>
        <p v-else-if="found.length === 0 && !error" class="text-mut mt-3">
            No other terminal sessions found.
        </p>
        <ul v-else class="mt-2">
            <li
                v-for="item in shown"
                :key="item.nativeId"
                class="border-line flex items-center gap-3 border-b px-3 py-2.5"
            >
                <span
                    class="size-1.5 shrink-0 rounded-full"
                    :class="agentIdentity(item.agent).dot"
                />
                <div class="min-w-0 flex-1">
                    <p class="text-ink truncate">
                        <bdi :dir="textDirection(item.title)">{{ item.title }}</bdi>
                    </p>
                    <p class="text-mut truncate font-mono text-[12px]">
                        {{ item.cwd }}
                        <span v-if="logins.label(item.agent, item.accountId)">
                            · {{ logins.label(item.agent, item.accountId) }}
                        </span>
                    </p>
                </div>
                <span class="text-faint font-mono text-[12px]">
                    {{ relativeTime(item.updatedAt) }}
                </span>
                <Button
                    variant="outline"
                    size="sm"
                    :disabled="opening !== null"
                    @click="open(item)"
                >
                    {{ opening === item.nativeId ? "Opening…" : "Open" }}
                </Button>
            </li>
        </ul>
    </section>
</template>
