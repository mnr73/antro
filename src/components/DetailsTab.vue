<script setup lang="ts">
import { computed, watch } from "vue";

import CopyButton from "@/components/CopyButton.vue";
import Button from "@/components/ui/Button.vue";
import { agentIdentity } from "@/lib/agents";
import { useDetailsStore } from "@/stores/details";
import { useLoginsStore } from "@/stores/logins";
import type { Session, SessionFolder } from "@/types/models";

const props = defineProps<{ session: Session; folders: SessionFolder[]; busy: boolean }>();
const store = useDetailsStore();
const logins = useLoginsStore();
const loaded = computed(() => store.entry(props.session.id));

// Again when a turn ends, since the context has grown.
watch(
    () => props.busy,
    (busy) => {
        if (!busy) void store.load(props.session.id);
    },
    { immediate: true },
);

const number = (n: number) => n.toLocaleString("en-US");
const short = (n: number) =>
    n >= 1_000_000 ? `${n / 1_000_000}M` : n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n);
const percent = (n: number, of: number) => (of ? Math.min(100, (n / of) * 100) : 0);
const when = (time: number) =>
    new Date(time).toLocaleString("en-GB", { dateStyle: "medium", timeStyle: "short" });

const APPROVALS = { ask: "Ask first", edits: "Auto edits", auto: "Auto", all: "Approve all" };

const facts = computed(() => {
    const s = props.session;
    const tree = props.folders.find((f) => f.role === "project" && f.worktreePath);
    const rows: [string, string | null | undefined][] = [
        ["State", s.state.replace("_", " ")],
        ["Agent", agentIdentity(s.agent).name],
        ["Account", logins.label(s.agent, s.accountId)],
        ["Model", s.model || "Default"],
        ["Effort", s.effort || "Auto"],
        ["Approvals", APPROVALS[s.approval ?? "ask"]],
        ["Project", s.projectName],
        ["Folder", s.cwd],
        ["Branch", tree?.branch],
        ["Attached folders", props.folders.length > 1 ? String(props.folders.length - 1) : null],
        ["Created", when(s.createdAt)],
        ["Last activity", when(s.lastActivityAt)],
    ];
    return rows.filter((row): row is [string, string] => !!row[1]);
});

const totals = computed(() => {
    const t = loaded.value.totals;
    if (!t) return [];
    return [
        ["Messages", number(t.messages)],
        ["Tool calls", number(t.toolCalls)],
        ["Tokens sent", number(t.tokensIn)],
        ["Tokens received", number(t.tokensOut)],
        ...(t.cost ? [["Cost", `$${t.cost.toFixed(4)}`]] : []),
    ];
});

const context = computed(() => loaded.value.agent?.context ?? null);
/** Parts that occupy the window, as opposed to room that is free or held back. */
const used = computed(() => context.value?.parts.filter((p) => !p.note && p.tokens) ?? []);
const SHADES = ["bg-claude", "bg-open", "bg-codex", "bg-gemini", "bg-custom", "bg-mut"];
</script>

<template>
    <div class="h-full overflow-y-auto">
        <div class="mx-auto flex max-w-[780px] flex-col gap-6 px-6 py-5">
            <section>
                <div class="mb-2 flex items-center gap-3">
                    <h2 class="text-ink font-semibold">Context</h2>
                    <span v-if="loaded.loading" class="text-faint animate-pulse text-[12px]">
                        Asking the agent…
                    </span>
                    <Button
                        class="ml-auto"
                        variant="ghost"
                        size="sm"
                        :disabled="loaded.loading"
                        @click="store.load(session.id)"
                    >
                        Refresh
                    </Button>
                </div>
                <p v-if="loaded.error" role="alert" class="text-warn">{{ loaded.error }}</p>
                <template v-if="context">
                    <p class="text-ink">
                        <span class="text-[20px] font-semibold">
                            {{ percent(context.used, context.max).toFixed(0) }}%
                        </span>
                        <span class="text-mut ml-2">
                            {{ short(context.used) }} of {{ short(context.max) }} tokens
                        </span>
                    </p>
                    <div
                        class="bg-panel-2 border-line mt-2 flex h-2.5 overflow-hidden rounded-full border"
                        role="img"
                        :aria-label="`${percent(context.used, context.max).toFixed(0)}% of the context used`"
                    >
                        <span
                            v-for="(part, i) in used"
                            :key="part.name"
                            :class="SHADES[i % SHADES.length]"
                            :style="{ width: `${percent(part.tokens!, context.max)}%` }"
                        />
                    </div>
                    <ul class="mt-2">
                        <li
                            v-for="part in context.parts"
                            :key="part.name"
                            class="border-line flex items-center gap-2 border-b py-1 text-[12px]"
                            :class="part.note ? 'text-faint' : 'text-body'"
                        >
                            <span
                                class="size-2 rounded-full"
                                :class="
                                    used.includes(part)
                                        ? SHADES[used.indexOf(part) % SHADES.length]
                                        : 'bg-line-2'
                                "
                            />
                            <span class="min-w-0 flex-1 truncate">{{ part.name }}</span>
                            <span class="font-mono">{{ number(part.tokens ?? 0) }}</span>
                            <span class="text-faint w-14 text-right font-mono">
                                {{ percent(part.tokens ?? 0, context.max).toFixed(1) }}%
                            </span>
                        </li>
                    </ul>
                </template>
                <p v-else-if="!loaded.loading && !loaded.error" class="text-faint">
                    Nothing to measure until the agent has answered once.
                </p>
            </section>

            <section>
                <h2 class="text-ink mb-2 font-semibold">Status</h2>
                <dl class="grid grid-cols-[160px_1fr] gap-x-4 gap-y-1 text-[12px]">
                    <template v-for="[label, value] in facts" :key="label">
                        <dt class="text-faint">{{ label }}</dt>
                        <dd class="text-ink break-all" dir="auto">{{ value }}</dd>
                    </template>
                    <template v-for="fact in loaded.agent?.facts" :key="fact.label">
                        <dt class="text-faint">{{ fact.label }}</dt>
                        <dd class="text-ink break-all">{{ fact.value }}</dd>
                    </template>
                    <template v-if="session.nativeSessionId">
                        <dt class="text-faint">Conversation id</dt>
                        <dd class="text-ink flex flex-wrap items-center gap-2 break-all">
                            <span class="font-mono">{{ session.nativeSessionId }}</span>
                            <CopyButton :text="session.nativeSessionId" label="Copy" />
                        </dd>
                    </template>
                </dl>
            </section>

            <section v-if="totals.length">
                <h2 class="text-ink mb-2 font-semibold">This session</h2>
                <dl class="grid grid-cols-[160px_1fr] gap-x-4 gap-y-1 text-[12px]">
                    <template v-for="[label, value] in totals" :key="label">
                        <dt class="text-faint">{{ label }}</dt>
                        <dd class="text-ink font-mono">{{ value }}</dd>
                    </template>
                </dl>
                <p class="text-faint mt-1 text-[11px]">
                    Counted by Antro; turns run in a terminal are not included in the tokens.
                </p>
            </section>

            <details
                v-for="group in loaded.agent?.groups"
                :key="group.title"
                class="border-line border-t pt-3"
            >
                <summary class="text-ink cursor-pointer font-semibold">
                    {{ group.title }}
                    <span class="text-faint ml-1 font-normal">{{ group.items.length }}</span>
                </summary>
                <ul class="mt-2 text-[12px]" dir="ltr">
                    <li
                        v-for="(item, i) in group.items"
                        :key="i"
                        class="border-line flex items-baseline gap-3 border-b py-1"
                    >
                        <span class="text-body min-w-0 flex-1 font-mono break-all">
                            {{ item.name }}
                        </span>
                        <span v-if="item.note" class="text-faint">{{ item.note }}</span>
                        <span v-if="item.tokens !== null" class="text-mut font-mono">
                            {{ number(item.tokens) }}
                        </span>
                    </li>
                </ul>
            </details>
        </div>
    </div>
</template>
