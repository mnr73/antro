<script setup lang="ts">
import { reactive, ref } from "vue";

import WorktreeSetup from "@/components/WorktreeSetup.vue";
import Button from "@/components/ui/Button.vue";
import { errorMessage, ipc, pickFolder } from "@/lib/ipc";
import { loadSetup, saveSetup } from "@/lib/worktreeSetup";
import type { LinkedFolder } from "@/types/models";

/** Choosing one more folder for a session, and whether to give it a worktree. */
const props = defineProps<{ disabled?: boolean; label: string }>();
const emit = defineEmits<{ add: [folder: LinkedFolder] }>();

const path = ref("");
const isolate = ref(false);
const setup = reactive({ copy: ".env*", run: "" });
const error = ref<string | null>(null);

async function choose() {
    const folder = await pickFolder();
    if (folder) path.value = folder;
}

async function toggle() {
    if (isolate.value && path.value) Object.assign(setup, await loadSetup(path.value));
}

async function add() {
    const folder = path.value.trim().replace(/(?<=.)\/+$/, "");
    if (!folder || props.disabled) return;
    error.value = null;
    try {
        const info = await ipc.inspectPath(folder);
        if (!info.exists) throw new Error("There is no such folder.");
        if (isolate.value) {
            if (!info.git) throw new Error("A worktree needs a git repository.");
            await saveSetup(folder, setup);
        }
        emit("add", { path: folder, worktree: isolate.value ? { ...setup } : null });
        path.value = "";
        isolate.value = false;
    } catch (err) {
        error.value = errorMessage(err);
    }
}
</script>

<template>
    <div class="flex flex-col gap-2">
        <div class="flex gap-2">
            <input
                v-model="path"
                placeholder="/path/to/another/repository"
                aria-label="Folder"
                dir="ltr"
                class="border-line bg-panel-2 text-ink min-w-0 flex-1 rounded-lg border px-3 py-1.5 font-mono text-[12px]"
                @keydown.enter.prevent="add"
            />
            <Button variant="outline" size="sm" @click="choose">Browse…</Button>
        </div>
        <label class="text-mut flex items-center gap-2 text-[12px]">
            <input v-model="isolate" type="checkbox" class="accent-ring" @change="toggle" />
            Give it a separate worktree
        </label>
        <WorktreeSetup v-if="isolate" :model-value="setup" />
        <Button
            variant="outline"
            size="sm"
            class="self-start"
            :disabled="disabled || !path.trim()"
            @click="add"
        >
            {{ label }}
        </Button>
        <p v-if="error" role="alert" class="text-warn text-[12px]">{{ error }}</p>
    </div>
</template>
