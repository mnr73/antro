<script setup lang="ts">
import { reactive, ref } from "vue";

import Button from "@/components/ui/Button.vue";
import { errorMessage } from "@/lib/ipc";
import * as sounds from "@/lib/sounds";
import type { SoundKind } from "@/lib/sounds";

const kinds = Object.keys(sounds.SOUNDS) as SoundKind[];
const muted = ref(sounds.isMuted());
const error = ref<string | null>(null);
const names = reactive(
    Object.fromEntries(kinds.map((k) => [k, sounds.customSound(k)?.name ?? null])),
);

async function choose(kind: SoundKind, event: Event) {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    error.value = null;
    try {
        await sounds.saveSound(kind, file);
        names[kind] = file.name;
        sounds.play(kind, { force: true });
    } catch (err) {
        error.value = errorMessage(err);
    }
}

function reset(kind: SoundKind) {
    sounds.resetSound(kind);
    names[kind] = null;
}
</script>

<template>
    <section class="border-line mt-5 border-t pt-4">
        <h2 class="text-ink font-semibold">Sounds</h2>
        <label class="text-mut my-2 flex items-center gap-2">
            <input type="checkbox" :checked="!muted" @change="sounds.setMuted((muted = !muted))" />
            Play sounds while this window is open
        </label>
        <p v-if="error" role="alert" class="text-warn mb-2">{{ error }}</p>
        <ul>
            <li
                v-for="kind in kinds"
                :key="kind"
                class="border-line flex flex-wrap items-center gap-3 border-b px-3 py-2"
            >
                <div class="min-w-0 flex-1">
                    <p class="text-ink">{{ sounds.SOUNDS[kind].label }}</p>
                    <p class="text-mut truncate text-[12px]">{{ names[kind] ?? "Built-in" }}</p>
                </div>
                <Button variant="outline" size="sm" @click="sounds.play(kind, { force: true })">
                    Test
                </Button>
                <label
                    class="border-line text-ink focus-within:border-ring cursor-pointer rounded-lg border px-3 py-1.5 text-[12px]"
                >
                    Choose file
                    <input
                        type="file"
                        accept="audio/*"
                        class="sr-only"
                        @change="choose(kind, $event)"
                    />
                </label>
                <Button v-if="names[kind]" variant="ghost" size="sm" @click="reset(kind)">
                    Reset
                </Button>
            </li>
        </ul>
    </section>
</template>
