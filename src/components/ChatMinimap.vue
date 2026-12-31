<script setup lang="ts">
import { useElementSize } from "@vueuse/core";
import { computed, ref, useTemplateRef } from "vue";

import { textDirection } from "@/lib/direction";

/** `index` is the question's position in the whole transcript. */
const props = defineProps<{ questions: { index: number; text: string }[] }>();
defineEmits<{ jump: [index: number] }>();

/** Height of one mark, and of the count above them. */
const MARK = 10;
const LABEL = 24;
const nav = useTemplateRef("nav");
const { height } = useElementSize(nav);
/** How many marks one column holds. */
const capacity = computed(() =>
    height.value ? Math.max(1, Math.floor((height.value - LABEL) / MARK)) : Infinity,
);
const MAX_COLUMNS = 3;
/** Each column is filled before the next begins; past the last full one, they all grow and scroll. */
const rows = computed(() => {
    const count = props.questions.length;
    return count <= capacity.value
        ? count
        : Math.max(capacity.value, Math.ceil(count / MAX_COLUMNS));
});
const columns = computed(() => Math.max(1, Math.ceil(props.questions.length / rows.value)));
/** Marks get narrower as columns are added. */
const SIZES = [
    { nav: "w-6", cell: "w-6", mark: "w-4" },
    { nav: "w-10", cell: "w-5", mark: "w-3.5" },
    { nav: "w-[42px]", cell: "w-3.5", mark: "w-2.5" },
];
const size = computed(() => SIZES[columns.value - 1]);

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
        ref="nav"
        aria-label="Your messages"
        class="absolute top-3 right-3 bottom-3 flex flex-col items-center justify-center"
        :class="size.nav"
        @mouseleave="preview = null"
    >
        <span class="text-faint mb-1 font-mono text-[12px]">{{ questions.length }}</span>
        <div
            dir="rtl"
            class="grid min-h-0 grid-flow-col content-start overflow-y-auto [scrollbar-width:none]"
            :style="{ gridTemplateRows: `repeat(${rows}, ${MARK}px)` }"
        >
            <button
                v-for="question in questions"
                :key="question.index"
                type="button"
                class="group flex justify-center py-[3px]"
                :class="size.cell"
                :aria-label="question.text.slice(0, 80)"
                @mouseenter="show(question.text, $event)"
                @focus="show(question.text, $event)"
                @blur="preview = null"
                @click="$emit('jump', question.index)"
            >
                <span
                    class="bg-line-2 group-hover:bg-ink group-focus-visible:bg-ink h-1 rounded-full"
                    :class="size.mark"
                />
            </button>
        </div>
        <p
            v-if="preview"
            role="tooltip"
            class="bg-panel-2 border-line-2 text-ink rounded-card pointer-events-none absolute right-full mr-2 line-clamp-3 w-64 border px-3 py-2 text-[12px]"
            :style="{ top: `${preview.top - 8}px` }"
            :dir="textDirection(preview.text)"
        >
            {{ preview.text }}
        </p>
    </nav>
</template>
