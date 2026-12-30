<script setup lang="ts">
import { useEventListener } from "@vueuse/core";
import { onMounted } from "vue";

import CommandPalette from "@/components/CommandPalette.vue";
import IconRail from "@/components/IconRail.vue";
import NewSessionDialog from "@/components/NewSessionDialog.vue";
import ProjectForm from "@/components/ProjectForm.vue";
import TopBar from "@/components/TopBar.vue";
import { useAgentsStore } from "@/stores/agents";
import { useEventsStore } from "@/stores/events";
import { usePermissionsStore } from "@/stores/permissions";
import { useProjectsStore } from "@/stores/projects";
import { useSessionsStore } from "@/stores/sessions";
import { useUiStore } from "@/stores/ui";
import Chat from "@/views/Chat.vue";
import Dashboard from "@/views/Dashboard.vue";
import Placeholder from "@/views/Placeholder.vue";
import Projects from "@/views/Projects.vue";
import Sessions from "@/views/Sessions.vue";
import Settings from "@/views/Settings.vue";

const ui = useUiStore();

onMounted(() => {
    // Listen first, then catch up, so no request falls in between.
    void useEventsStore()
        .start()
        .then(() => usePermissionsStore().load())
        .catch(() => {}); // Without the core, the stores above already say so.
    void useProjectsStore().load();
    void useSessionsStore().load();
    void useAgentsStore().load();
});

useEventListener("keydown", (e: KeyboardEvent) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        if (ui.projectForm === null && ui.newSessionFor === null) ui.paletteOpen = !ui.paletteOpen;
    }
});
</script>

<template>
    <div class="flex h-full">
        <IconRail />
        <div class="flex min-w-0 flex-1 flex-col">
            <TopBar />
            <main
                class="rounded-panel border-line bg-panel mx-[22px] mb-5 min-h-0 flex-1 overflow-hidden border shadow-[0_24px_60px_rgb(0_0_0/0.35)]"
            >
                <Dashboard v-if="ui.view === 'dashboard'" />
                <Projects v-else-if="ui.view === 'projects'" />
                <Sessions v-else-if="ui.view === 'sessions'" />
                <Settings v-else-if="ui.view === 'settings'" />
                <Chat v-else-if="ui.view === 'chat'" />
                <Placeholder
                    v-else-if="ui.view === 'machines'"
                    title="Machines"
                    note="Remote machines over SSH come in a later phase."
                />
                <Placeholder
                    v-else
                    title="Providers"
                    note="Providers and models arrive with the OpenCode and Codex adapters."
                />
            </main>
        </div>
        <CommandPalette />
        <ProjectForm />
        <NewSessionDialog />
    </div>
</template>
