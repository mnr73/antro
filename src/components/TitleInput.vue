<script setup lang="ts">
import { onMounted, ref, useTemplateRef } from "vue";

import { textDirection } from "@/lib/direction";

const props = defineProps<{ title: string }>();
const emit = defineEmits<{ save: [title: string]; cancel: [] }>();
const value = ref(props.title);
const input = useTemplateRef("input");
/** Enter or Escape also blurs the field as it goes away; only the first one counts. */
let done = false;

onMounted(() => {
    input.value?.focus();
    input.value?.select();
});

function finish(save: boolean) {
    if (done) return;
    done = true;
    const title = value.value.trim();
    if (save && title && title !== props.title) emit("save", title);
    else emit("cancel");
}
</script>

<template>
    <input
        ref="input"
        v-model="value"
        aria-label="Session title"
        maxlength="200"
        class="bg-panel-2 border-ring text-ink w-full min-w-0 rounded-md border px-2 py-0.5 outline-none"
        :dir="textDirection(value)"
        @click.stop
        @dblclick.stop
        @keydown.enter.prevent="!$event.isComposing && finish(true)"
        @keydown.esc.stop.prevent="finish(false)"
        @blur="finish(true)"
    />
</template>
