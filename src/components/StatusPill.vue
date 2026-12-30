<script setup lang="ts">
import { computed } from "vue";

import type { SessionState } from "@/types/events";

const props = defineProps<{ state: SessionState }>();

const STYLES: Record<SessionState, [label: string, style: string]> = {
    initializing: ["Initializing", "bg-mut/12 text-mut"],
    idle: ["Idle", "bg-mut/12 text-mut"],
    running: ["Running", "bg-ok/12 text-ok"],
    waiting_input: ["Waiting for input", "bg-codex/12 text-codex"],
    waiting_approval: ["Needs approval", "bg-warn/12 text-warn"],
    completed: ["Completed", "bg-mut/12 text-mut"],
    failed: ["Failed", "bg-warn/12 text-warn"],
    stopped: ["Stopped", "bg-mut/12 text-mut"],
};
const style = computed(() => STYLES[props.state]);
</script>

<template>
    <span
        class="inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-[11.5px]"
        :class="style[1]"
    >
        <span class="size-1.5 rounded-full bg-current" />
        {{ style[0] }}
    </span>
</template>
