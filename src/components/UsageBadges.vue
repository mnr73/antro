<script setup lang="ts">
import { useDocumentVisibility, useIntervalFn } from "@vueuse/core";
import { computed, watch } from "vue";

import { usageBadges } from "@/lib/badges";
import { useAccountStore } from "@/stores/account";
import { useAgentsStore } from "@/stores/agents";
import { useUiStore } from "@/stores/ui";

const props = defineProps<{ agent: string; login: string | null; busy: boolean }>();
const account = useAccountStore();
const agents = useAgentsStore();
const ui = useUiStore();
const badges = computed(() => usageBadges(account.entry(props.agent, props.login).report));

/** Asking costs no tokens, but it does start the CLI, so not too often. */
function refresh(maxAge: number) {
    if (agents.byId(props.agent)?.capabilities.account !== true) return;
    const stale = Date.now() - (account.entry(props.agent, props.login).fetchedAt ?? 0) > maxAge;
    if (stale) void account.load(props.agent, props.login, { force: true });
}

const visibility = useDocumentVisibility();
watch(
    () => [props.agent, props.login, agents.byId(props.agent)],
    () => refresh(5 * 60_000),
    { immediate: true },
);
// A finished turn is when the numbers move.
watch(
    () => props.busy,
    (busy) => !busy && refresh(60_000),
);
useIntervalFn(() => visibility.value === "visible" && refresh(5 * 60_000), 60_000);
</script>

<template>
    <button
        v-for="badge in badges"
        :key="badge.text"
        type="button"
        class="rounded-full border px-2.5 py-0.5 text-[12px] whitespace-nowrap tabular-nums"
        :class="badge.tone === 'warn' ? 'border-warn text-warn' : 'border-ok text-ok'"
        :title="badge.title"
        @click="ui.view = 'providers'"
    >
        {{ badge.text }}
    </button>
</template>
