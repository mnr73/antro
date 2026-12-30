<script setup lang="ts">
import { computed } from "vue";
import Denied from "~icons/lucide/ban";
import Ok from "~icons/lucide/check";
import Running from "~icons/lucide/loader-circle";
import Stopped from "~icons/lucide/square";
import Failed from "~icons/lucide/x";

import type { Entry } from "@/types/models";

const props = defineProps<{ tool: Extract<Entry, { kind: "tool" }> }>();

/** The most telling argument, whatever the tool calls it. */
const target = computed(() => {
    const input = (props.tool.input ?? {}) as Record<string, unknown>;
    const value = ["command", "file_path", "path", "pattern", "query", "url", "description"]
        .map((key) => input[key])
        .find((v) => typeof v === "string");
    return (value as string | undefined) ?? "";
});

const STATUS = {
    running: { icon: Running, label: "Running", style: "text-mut animate-spin" },
    ok: { icon: Ok, label: "Done", style: "text-ok" },
    error: { icon: Failed, label: "Failed", style: "text-warn" },
    denied: { icon: Denied, label: "Denied", style: "text-warn" },
    stopped: { icon: Stopped, label: "Stopped", style: "text-faint" },
};
</script>

<template>
    <details class="border-line rounded-card border">
        <summary class="flex cursor-pointer items-center gap-2.5 px-3 py-2">
            <component
                :is="STATUS[tool.status].icon"
                class="size-3.5 shrink-0"
                :class="STATUS[tool.status].style"
            />
            <span class="text-ink shrink-0">{{ tool.name }}</span>
            <span class="text-mut min-w-0 flex-1 truncate font-mono text-[12px]" dir="ltr">
                {{ target }}
            </span>
            <span class="text-faint text-[11.5px]">{{ STATUS[tool.status].label }}</span>
        </summary>
        <div class="border-line bg-code border-t px-3 py-2 font-mono text-[12px]" dir="ltr">
            <pre class="text-mut max-h-40 overflow-auto whitespace-pre-wrap">{{
                JSON.stringify(tool.input, null, 2)
            }}</pre>
            <pre
                v-if="tool.output"
                class="border-line mt-2 max-h-72 overflow-auto border-t pt-2 whitespace-pre-wrap"
                >{{ tool.output }}</pre>
        </div>
    </details>
</template>
