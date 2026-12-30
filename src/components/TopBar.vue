<script setup lang="ts">
import Plus from "~icons/lucide/plus";
import Search from "~icons/lucide/search";

import Button from "@/components/ui/Button.vue";
import { useUiStore } from "@/stores/ui";

const ui = useUiStore();
</script>

<template>
    <header class="flex h-[66px] shrink-0 items-center gap-4 px-[22px]">
        <button
            type="button"
            class="border-line bg-panel text-faint flex h-[42px] w-[440px] items-center gap-3 rounded-[11px] border px-3.5"
            @click="ui.paletteOpen = true"
        >
            <Search class="size-4" />
            <span>Search projects and pages…</span>
            <kbd class="border-line ml-auto rounded-md border px-1.5 font-mono text-[11px]">⌘K</kbd>
        </button>
        <Button class="ml-auto" variant="outline" @click="ui.projectForm = 'new'">
            <Plus class="size-4" /> New project
        </Button>
        <Button @click="ui.newSessionFor = ''"> <Plus class="size-4" /> New session </Button>
    </header>
</template>
