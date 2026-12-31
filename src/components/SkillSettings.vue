<script setup lang="ts">
import { computed, onMounted, ref } from "vue";

import Button from "@/components/ui/Button.vue";
import { errorMessage, pickFolder } from "@/lib/ipc";
import { useSkillsStore } from "@/stores/skills";

const store = useSkillsStore();
const typed = ref("");
const error = ref<string | null>(null);
onMounted(store.load);

const counts = computed(() =>
    store.folders.map((folder) => ({
        folder,
        count: store.catalog.filter((s) => s.folder === folder).length,
    })),
);

async function save(next: string[]) {
    error.value = null;
    try {
        await store.setFolders(next);
    } catch (err) {
        error.value = errorMessage(err);
    }
}
async function add() {
    const folder = typed.value.trim();
    if (!folder) return;
    typed.value = "";
    await save([...store.folders, folder]);
}
async function browse() {
    const folder = await pickFolder();
    if (folder) await save([...store.folders, folder]);
}
</script>

<template>
    <section class="border-line mt-5 border-t pt-4">
        <h2 class="text-ink font-semibold">Skill folders</h2>
        <p class="text-mut my-2">
            Antro looks for SKILL.md files in these folders, so you can ask an agent to read them.
        </p>
        <ul class="flex flex-col gap-1">
            <li v-for="row in counts" :key="row.folder" class="flex items-center gap-3">
                <span class="text-ink font-mono text-[12px]" dir="ltr">{{ row.folder }}</span>
                <span class="text-faint text-[12px]">{{ row.count }} skills</span>
                <Button
                    variant="ghost"
                    size="sm"
                    @click="save(store.folders.filter((f) => f !== row.folder))"
                >
                    Remove
                </Button>
            </li>
        </ul>
        <form class="mt-2 flex flex-wrap gap-2" @submit.prevent="add">
            <input
                v-model="typed"
                placeholder="~/.claude/skills"
                aria-label="Skill folder"
                class="border-line bg-panel-2 text-ink w-80 rounded-lg border px-3 py-1.5 font-mono text-[12px]"
            />
            <Button type="submit" size="sm" :disabled="!typed.trim()">Add</Button>
            <Button variant="outline" size="sm" @click="browse">Browse…</Button>
        </form>
        <p v-if="error || store.error" role="alert" class="text-warn mt-2">
            {{ error || store.error }}
        </p>
    </section>
</template>
