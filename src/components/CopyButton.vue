<script setup lang="ts">
import { useClipboard } from "@vueuse/core";
import Done from "~icons/lucide/check";
import Copy from "~icons/lucide/copy";

defineProps<{ text: string; label?: string }>();
// `legacy` falls back to the old copy command where the clipboard API is refused.
const { copy, copied } = useClipboard({ legacy: true });
</script>

<template>
    <button
        type="button"
        class="text-faint hover:text-ink hover:bg-panel-2 inline-flex items-center gap-1.5 rounded-md px-1.5 py-1 text-[12px]"
        @click="copy(text)"
    >
        <component :is="copied ? Done : Copy" class="size-3.5" :class="copied && 'text-ok'" />
        <span aria-live="polite">{{ copied ? "Copied" : (label ?? "Copy") }}</span>
    </button>
</template>
