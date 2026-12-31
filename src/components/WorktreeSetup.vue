<script setup lang="ts">
/** What a fresh checkout needs before it is usable. */
const setup = defineModel<{ copy: string; run: string }>({ required: true });
const field = "border-line bg-panel-2 text-ink rounded-lg border px-3 py-1.5 font-mono text-[12px]";
</script>

<template>
    <div class="flex flex-col gap-2">
        <label class="text-faint flex flex-col gap-1 text-[12px]">
            Copy these files (git does not carry ignored ones)
            <input v-model="setup.copy" placeholder=".env*" dir="ltr" :class="field" />
        </label>
        <label class="text-faint flex flex-col gap-1 text-[12px]">
            Then run
            <input v-model="setup.run" placeholder="pnpm install" dir="ltr" :class="field" />
        </label>
    </div>
</template>
