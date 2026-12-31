<script setup lang="ts">
import { ref, useTemplateRef } from "vue";

import Button from "@/components/ui/Button.vue";
import { errorMessage, ipc, setRemotePicker } from "@/lib/ipc";
import type { Browse } from "@/types/models";

/** Stands in for the system's folder picker, which cannot see a server's disk. */
const dialog = useTemplateRef("dialog");
const listing = ref<Browse | null>(null);
const typed = ref("");
const error = ref<string | null>(null);
let answer: ((path: string | null) => void) | null = null;

async function open(path: string | null) {
    try {
        listing.value = await ipc.browseDirs(path);
        typed.value = listing.value.path;
        error.value = null;
    } catch (err) {
        error.value = errorMessage(err);
    }
}

setRemotePicker(async () => {
    await open(null);
    dialog.value?.showModal();
    return new Promise((resolve) => (answer = resolve));
});

function finish(path: string | null) {
    answer?.(path);
    answer = null;
    dialog.value?.close();
}
const child = (name: string) => `${listing.value!.path.replace(/\/$/, "")}/${name}`;
</script>

<template>
    <dialog
        ref="dialog"
        class="border-line-2 bg-panel rounded-card w-[520px] border p-0"
        @close="finish(null)"
    >
        <div class="flex flex-col gap-3 p-4">
            <h2 class="text-ink font-semibold">Choose a folder on the server</h2>
            <form @submit.prevent="open(typed)">
                <input
                    v-model="typed"
                    aria-label="Folder path"
                    dir="ltr"
                    class="border-line bg-panel-2 text-ink w-full rounded-lg border px-3 py-1.5 font-mono text-[12px]"
                />
            </form>
            <p v-if="error" role="alert" class="text-warn">{{ error }}</p>
            <ul class="border-line h-72 overflow-y-auto rounded-lg border p-1" dir="ltr">
                <li v-if="listing?.parent">
                    <button
                        type="button"
                        class="hover:bg-panel-2 text-mut w-full rounded px-2 py-1 text-left"
                        @click="open(listing.parent)"
                    >
                        ..
                    </button>
                </li>
                <li v-for="name in listing?.dirs" :key="name">
                    <button
                        type="button"
                        class="hover:bg-panel-2 text-ink w-full truncate rounded px-2 py-1 text-left"
                        :class="name.startsWith('.') && 'opacity-60'"
                        @click="open(child(name))"
                    >
                        {{ name }}
                    </button>
                </li>
            </ul>
            <div class="flex justify-end gap-2">
                <Button variant="ghost" size="sm" @click="finish(null)">Cancel</Button>
                <Button size="sm" :disabled="!listing" @click="finish(listing!.path)">
                    Choose this folder
                </Button>
            </div>
        </div>
    </dialog>
</template>
