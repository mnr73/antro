<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";

import AccountBar from "@/components/AccountBar.vue";
import UsageMeter from "@/components/UsageMeter.vue";
import Button from "@/components/ui/Button.vue";
import { compactNumber, relativeTime } from "@/lib/format";
import { useAccountStore } from "@/stores/account";
import { useLoginsStore } from "@/stores/logins";
import type { AgentInfo } from "@/types/models";

const props = defineProps<{ agent: AgentInfo }>();
const store = useAccountStore();
const login = ref<string | null>(null);
const account = computed(() => store.entry(props.agent.id, login.value));
const report = computed(() => account.value.report);

const periods = computed(() => {
    const usage = account.value.usage;
    return usage
        ? [
              { label: "Last 24 hours", totals: usage.lastDay },
              { label: "Last 7 days", totals: usage.lastWeek },
              { label: "All time", totals: usage.allTime },
          ]
        : [];
});

function refresh(force: boolean) {
    void store.loadUsage(props.agent.id, login.value);
    if (props.agent.capabilities.account && props.agent.detection.installed) {
        void store.load(props.agent.id, login.value, { force });
    }
}
onMounted(() => {
    void useLoginsStore().load();
    refresh(false);
});
watch(login, () => refresh(false));
</script>

<template>
    <div class="flex flex-col gap-6 px-5 py-5">
        <AccountBar v-if="agent.capabilities.accounts" v-model="login" :agent="agent.id" />
        <div class="flex items-center gap-3">
            <p class="text-faint text-[12px]" aria-live="polite">
                <template v-if="account.loading">Asking the CLI…</template>
                <template v-else-if="account.fetchedAt">
                    Updated {{ relativeTime(account.fetchedAt) }} ago. Checking does not use tokens.
                </template>
            </p>
            <Button
                class="ml-auto"
                variant="outline"
                size="sm"
                :disabled="account.loading"
                @click="refresh(true)"
            >
                Refresh
            </Button>
        </div>
        <p v-if="account.error" role="alert" class="text-warn">{{ account.error }}</p>

        <section v-if="report?.meters.length">
            <h3 class="text-ink mb-3 font-semibold">Plan limits</h3>
            <div class="grid gap-4 md:grid-cols-2">
                <UsageMeter v-for="m in report.meters" :key="m.label" :meter="m" />
            </div>
            <p v-if="report.breakdown.length" class="text-mut mt-3 text-[12px]">
                This week’s use:
                {{
                    report.breakdown
                        .map((part) => `${part.label} ${Math.round(part.percent)}%`)
                        .join(", ")
                }}
            </p>
        </section>

        <section v-if="periods.length">
            <h3 class="text-ink mb-2 font-semibold">Tokens used through Antro</h3>
            <table class="w-full text-left tabular-nums">
                <thead class="text-faint text-[12px]">
                    <tr class="border-line border-b">
                        <th class="py-2 font-medium">Period</th>
                        <th class="text-right font-medium">Turns</th>
                        <th class="text-right font-medium">Input</th>
                        <th class="text-right font-medium">Output</th>
                        <th class="text-right font-medium">API-price equivalent</th>
                    </tr>
                </thead>
                <tbody>
                    <tr v-for="p in periods" :key="p.label" class="border-line border-b">
                        <td class="text-ink py-2">{{ p.label }}</td>
                        <td class="text-right">{{ p.totals.turns }}</td>
                        <td class="text-right">{{ compactNumber(p.totals.tokensIn) }}</td>
                        <td class="text-right">{{ compactNumber(p.totals.tokensOut) }}</td>
                        <td class="text-right">${{ p.totals.cost.toFixed(2) }}</td>
                    </tr>
                </tbody>
            </table>
        </section>

        <section v-if="report?.facts.length">
            <h3 class="text-ink mb-2 font-semibold">Account</h3>
            <dl class="grid grid-cols-[180px_1fr] gap-y-1.5">
                <template v-for="fact in report.facts" :key="fact.label">
                    <dt class="text-mut">{{ fact.label }}</dt>
                    <dd class="text-ink break-words">{{ fact.value }}</dd>
                </template>
            </dl>
        </section>

        <section v-if="report?.bonuses?.length">
            <h3 class="text-ink mb-1 font-semibold">Offers</h3>
            <p v-for="name in report.bonuses" :key="name" class="text-ok">{{ name }}</p>
        </section>

        <section v-if="report?.unrecognised.length">
            <h3 class="text-ink mb-1 font-semibold">Also reported by the CLI</h3>
            <p class="text-mut mb-2">
                Antro does not understand these yet. Limit grants or promotions would show here.
            </p>
            <dl class="font-mono text-[12px]">
                <div v-for="fact in report.unrecognised" :key="fact.label" class="py-1">
                    <dt class="text-ink">{{ fact.label }}</dt>
                    <dd class="text-mut break-all">{{ fact.value }}</dd>
                </div>
            </dl>
        </section>

        <details v-if="report?.models.length">
            <summary class="text-ink cursor-pointer font-semibold">
                Models ({{ report.models.length }})
            </summary>
            <ul class="mt-2">
                <li v-for="m in report.models" :key="m.id" class="border-line border-b py-2">
                    <span class="text-ink">{{ m.name }}</span>
                    <span class="text-faint ml-2 font-mono text-[12px]">{{ m.id }}</span>
                    <p class="text-mut text-[12px]">{{ m.description }}</p>
                </li>
            </ul>
        </details>

        <details v-if="report?.commands.length">
            <summary class="text-ink cursor-pointer font-semibold">
                Commands ({{ report.commands.length }})
            </summary>
            <p class="text-mut mt-1 text-[12px]">Type / in a chat to use one.</p>
            <ul class="mt-2">
                <li v-for="c in report.commands" :key="c.name" class="border-line border-b py-2">
                    <span class="text-ink font-mono">/{{ c.name }}</span>
                    <p class="text-mut line-clamp-2 text-[12px]">{{ c.description }}</p>
                </li>
            </ul>
        </details>
    </div>
</template>
