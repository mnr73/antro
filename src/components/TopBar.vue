<script setup lang="ts">
import Plus from "~icons/lucide/plus";
import Search from "~icons/lucide/search";

import Button from "@/components/ui/Button.vue";
import { useMachinesStore } from "@/stores/machines";
import { useUiStore } from "@/stores/ui";

const ui = useUiStore();
const machines = useMachinesStore();
</script>

<template>
    <header class="flex h-14 shrink-0 items-center gap-3 px-2">
        <button
            type="button"
            class="border-line bg-panel text-faint flex h-[42px] w-[440px] items-center gap-3 rounded-[11px] border px-3.5"
            @click="ui.paletteOpen = true"
        >
            <Search class="size-4" />
            <span>Search projects and pages…</span>
            <kbd class="border-line ml-auto rounded-md border px-1.5 font-mono text-[12px]">⌘K</kbd>
        </button>
        <select
            v-if="machines.machines.length"
            :value="machines.active"
            aria-label="Machine"
            class="bg-panel rounded-lg border py-2 pl-3 text-[12px]"
            :class="machines.active ? 'border-ring text-claude' : 'border-line text-ink'"
            :disabled="machines.connecting !== null"
            @change="machines.use(($event.target as HTMLSelectElement).value)"
        >
            <option value="">This computer</option>
            <option v-for="m in machines.machines" :key="m.destination" :value="m.destination">
                {{ m.name }}
            </option>
        </select>
        <Button class="ml-auto" variant="outline" @click="ui.projectForm = 'new'">
            <Plus class="size-4" /> New project
        </Button>
        <Button @click="ui.newSessionFor = ''"> <Plus class="size-4" /> New session </Button>
    </header>
</template>
