<script setup lang="ts">
import { type Component, computed } from "vue";
import Projects from "~icons/lucide/folder";
import Dashboard from "~icons/lucide/layout-grid";
import Sessions from "~icons/lucide/message-square";
import Machines from "~icons/lucide/server";
import Settings from "~icons/lucide/sliders-vertical";
import Logo from "~icons/lucide/sparkle";
import Providers from "~icons/lucide/zap";

import { type View, useUiStore } from "@/stores/ui";

const ui = useUiStore();

/** An open chat belongs to Sessions. */
const active = computed(() => (ui.view === "chat" ? "sessions" : ui.view));

const items: { view: View; label: string; icon: Component }[] = [
    { view: "dashboard", label: "Dashboard", icon: Dashboard },
    { view: "projects", label: "Projects", icon: Projects },
    { view: "sessions", label: "Sessions", icon: Sessions },
    { view: "machines", label: "Machines", icon: Machines },
    { view: "providers", label: "Providers", icon: Providers },
    { view: "settings", label: "Settings", icon: Settings },
];
</script>

<template>
    <nav class="border-line flex w-[62px] shrink-0 flex-col items-center gap-1.5 border-r py-4">
        <div class="bg-ink text-bg mb-4 grid size-[34px] place-items-center rounded-[10px]">
            <Logo class="size-[18px]" />
        </div>
        <button
            v-for="item in items"
            :key="item.view"
            type="button"
            :title="item.label"
            :aria-label="item.label"
            :aria-current="active === item.view ? 'page' : undefined"
            class="rounded-control grid size-[38px] place-items-center"
            :class="[
                active === item.view ? 'bg-panel-2 text-ink' : 'text-rail hover:text-ink',
                item.view === 'settings' && 'mt-auto',
            ]"
            @click="ui.view = item.view"
        >
            <component :is="item.icon" class="size-[18px]" />
        </button>
    </nav>
</template>
