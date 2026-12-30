<script setup lang="ts">
import { computed, ref, useTemplateRef, watch } from "vue";

import { useProjectsStore } from "@/stores/projects";
import { type View, useUiStore } from "@/stores/ui";

const ui = useUiStore();
const store = useProjectsStore();
const dialog = useTemplateRef("dialog");
const query = ref("");

const PAGES: View[] = ["dashboard", "projects", "sessions", "machines", "providers", "settings"];

const results = computed(() => {
    const needle = query.value.trim().toLowerCase();
    const all = [
        ...PAGES.map((view) => ({
            key: view,
            label: view[0].toUpperCase() + view.slice(1),
            hint: "Page",
            run: () => (ui.view = view),
        })),
        ...store.projects.map((project) => ({
            key: project.id,
            label: project.name,
            hint: project.path,
            run: () => (ui.projectForm = project),
        })),
    ];
    return all.filter((r) => `${r.label} ${r.hint}`.toLowerCase().includes(needle));
});

watch(
    () => ui.paletteOpen,
    (open) => {
        if (!open) return dialog.value?.close();
        query.value = "";
        dialog.value?.showModal();
    },
);

function choose(result: (typeof results.value)[number] | undefined) {
    if (!result) return;
    ui.paletteOpen = false;
    result.run();
}
</script>

<template>
    <dialog
        ref="dialog"
        class="border-line-2 bg-panel rounded-card mt-24 w-[520px] border p-2"
        @close="ui.paletteOpen = false"
    >
        <form @submit.prevent="choose(results[0])">
            <input
                v-model="query"
                autofocus
                aria-label="Search"
                placeholder="Search projects and pages…"
                class="border-line text-ink focus:border-ring w-full border-b bg-transparent px-3 py-2 outline-none"
            />
        </form>
        <ul class="max-h-72 overflow-y-auto pt-1">
            <li v-for="result in results" :key="result.key">
                <button
                    type="button"
                    class="rounded-control hover:bg-panel-2 flex w-full justify-between gap-4 px-3 py-2 text-left"
                    @click="choose(result)"
                >
                    <span class="text-ink">{{ result.label }}</span>
                    <span class="text-faint truncate font-mono text-[12px]">{{ result.hint }}</span>
                </button>
            </li>
            <li v-if="results.length === 0" class="text-faint px-3 py-2">No matches</li>
        </ul>
    </dialog>
</template>
