<script setup lang="ts">
import { computed } from "vue";

import { parseDiff } from "@/lib/diff";
import type { FileText } from "@/types/models";

const props = defineProps<{ diff: FileText }>();
const rows = computed(() => parseDiff(props.diff.content));
const tint = { add: "bg-ok/10", del: "bg-warn/10", hunk: "text-faint bg-panel-2" };
</script>

<template>
    <div class="bg-code text-[12px] leading-5" dir="ltr">
        <p v-if="rows.length === 0" class="text-faint px-4 py-3">No text changes to show.</p>
        <div v-else class="w-max min-w-full font-mono">
            <template v-for="(row, i) in rows" :key="i">
                <div
                    v-if="row.kind === 'file'"
                    class="border-line text-ink bg-panel border-y px-4 py-1.5"
                >
                    {{ row.text }}
                </div>
                <div v-else class="flex" :class="tint[row.kind as keyof typeof tint]">
                    <template v-if="row.kind !== 'hunk' && row.kind !== 'note'">
                        <span class="text-rail w-11 shrink-0 pr-2 text-right select-none">
                            {{ row.old }}
                        </span>
                        <span class="text-rail w-11 shrink-0 pr-2 text-right select-none">
                            {{ row.new }}
                        </span>
                        <span
                            class="w-4 shrink-0 select-none"
                            :class="row.kind === 'add' ? 'text-ok' : 'text-warn'"
                        >
                            {{ row.kind === "add" ? "+" : row.kind === "del" ? "−" : "" }}
                        </span>
                    </template>
                    <span
                        class="pr-4 whitespace-pre"
                        :class="row.kind === 'note' && 'text-faint'"
                        >{{ row.text || " " }}</span
                    >
                </div>
            </template>
        </div>
        <p v-if="diff.truncated" class="text-warn px-4 py-2">Too large; only the start is shown.</p>
    </div>
</template>
