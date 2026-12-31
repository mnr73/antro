<script setup lang="ts">
import { ref } from "vue";

import { textDirection } from "@/lib/direction";

/** `index` is the question's position in the whole transcript. */
defineProps<{ questions: { index: number; text: string }[] }>();
defineEmits<{ jump: [index: number] }>();

const preview = ref<{ text: string; top: number } | null>(null);

function show(text: string, event: Event) {
    const mark = event.currentTarget as HTMLElement;
    const nav = mark.closest("nav")!;
    const top = mark.getBoundingClientRect().top - nav.getBoundingClientRect().top;
    preview.value = { text: text.slice(0, 180), top };
}
</script>

<template>
    <nav
        aria-label="Your messages"
        class="absolute top-3 right-3 bottom-3 flex w-6 flex-col items-center justify-center"
        @mouseleave="preview = null"
    >
        <span class="text-faint mb-1 font-mono text-[12px]">{{ questions.length }}</span>
        <div class="flex min-h-0 flex-col overflow-y-auto [scrollbar-width:none]">
            <button
                v-for="question in questions"
                :key="question.index"
                type="button"
                class="group flex w-6 shrink-0 justify-center py-[3px]"
                :aria-label="question.text.slice(0, 80)"
                @mouseenter="show(question.text, $event)"
                @focus="show(question.text, $event)"
                @blur="preview = null"
                @click="$emit('jump', question.index)"
            >
                <span
                    class="bg-line-2 group-hover:bg-ink group-focus-visible:bg-ink h-1 w-4 rounded-full"
                />
            </button>
        </div>
        <p
            v-if="preview"
            role="tooltip"
            class="bg-panel-2 border-line-2 text-ink rounded-card pointer-events-none absolute right-8 line-clamp-3 w-64 border px-3 py-2 text-[12px]"
            :style="{ top: `${preview.top - 8}px` }"
            :dir="textDirection(preview.text)"
        >
            {{ preview.text }}
        </p>
    </nav>
</template>
