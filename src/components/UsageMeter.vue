<script setup lang="ts">
import { computed } from "vue";

import { timeUntil } from "@/lib/format";
import type { Meter } from "@/types/models";

const props = defineProps<{ meter: Meter }>();
// Coral is reserved for warnings, so a normal meter stays neutral.
const colour = computed(() => (props.meter.severity === "normal" ? "bg-claude" : "bg-warn"));
const resets = computed(() => {
    const at = props.meter.resetsAt;
    if (!at) return null;
    const exact = new Intl.DateTimeFormat("en-GB", {
        weekday: "short",
        hour: "2-digit",
        minute: "2-digit",
    }).format(new Date(at));
    return `Resets ${timeUntil(at)} (${exact})`;
});
</script>

<template>
    <div>
        <div class="flex items-baseline justify-between gap-4">
            <span class="text-ink">{{ meter.label }}</span>
            <span class="tabular-nums" :class="meter.severity === 'normal' ? '' : 'text-warn'">
                {{ Math.round(meter.percent) }}% used
            </span>
        </div>
        <div
            class="bg-panel-2 mt-1.5 h-1.5 overflow-hidden rounded-full"
            role="progressbar"
            :aria-label="meter.label"
            :aria-valuenow="Math.round(meter.percent)"
            aria-valuemin="0"
            aria-valuemax="100"
        >
            <div
                class="h-full rounded-full"
                :class="colour"
                :style="{ width: `${Math.min(100, meter.percent)}%` }"
            />
        </div>
        <p v-if="resets" class="text-faint mt-1 text-[12px]">{{ resets }}</p>
    </div>
</template>
