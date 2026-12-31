<script setup lang="ts">
import { useEventListener } from "@vueuse/core";
import { onMounted } from "vue";

import CommandPalette from "@/components/CommandPalette.vue";
import IconRail from "@/components/IconRail.vue";
import NewSessionDialog from "@/components/NewSessionDialog.vue";
import ProjectForm from "@/components/ProjectForm.vue";
import RemoteFolderDialog from "@/components/RemoteFolderDialog.vue";
import TopBar from "@/components/TopBar.vue";
import { onCoreConnected } from "@/lib/ipc";
import { useAccountStore } from "@/stores/account";
import { useAgentsStore } from "@/stores/agents";
import { useAppearanceStore } from "@/stores/appearance";
import { useChatStore } from "@/stores/chat";
import { useEventsStore } from "@/stores/events";
import { useLoginsStore } from "@/stores/logins";
import { usePermissionsStore } from "@/stores/permissions";
import { useProjectsStore } from "@/stores/projects";
import { useSessionsStore } from "@/stores/sessions";
import { useUiStore } from "@/stores/ui";
import { useUpdateStore } from "@/stores/update";
import Chat from "@/views/Chat.vue";
import Dashboard from "@/views/Dashboard.vue";
import Machines from "@/views/Machines.vue";
import Projects from "@/views/Projects.vue";
import Sessions from "@/views/Sessions.vue";
import Settings from "@/views/Settings.vue";

const ui = useUiStore();
const appearance = useAppearanceStore();

onMounted(() => {
    // Listen first, then catch up, so no request falls in between.
    void useEventsStore()
        .start()
        .then(() => usePermissionsStore().load())
        .catch(() => {}); // Without the core, the stores above already say so.
    void useProjectsStore().load();
    void useSessionsStore().load();
    void useAgentsStore().load();
    if (import.meta.env.PROD) void useUpdateStore().lookForUpdate({ quiet: true });
    void useLoginsStore().load();
    // Anything may have changed while there was no core to report it.
    void onCoreConnected((outdated) => {
        ui.coreOutdated = outdated;
        void usePermissionsStore().load();
        void useProjectsStore().load();
        void useSessionsStore().load();
        void useAgentsStore().load();
        useAccountStore().refreshAll();
        void useLoginsStore().load();
        if (ui.activeSessionId) void useChatStore().load(ui.activeSessionId);
    });
});

useEventListener("keydown", (e: KeyboardEvent) => {
    if ((e.metaKey || e.ctrlKey) && ["=", "+", "-", "0"].includes(e.key)) {
        e.preventDefault();
        if (e.key === "0") appearance.scale = 100;
        else appearance.zoom(e.key === "-" ? -1 : 1);
        return;
    }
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
            <p v-if="ui.coreOutdated" role="status" class="text-mut mx-2 mb-2 text-[12px]">
                Agents are still working in the previous version of the core. It updates itself when
                they finish.
            </p>
            <main
                class="rounded-panel border-line bg-panel mx-2 mb-2 min-h-0 flex-1 overflow-hidden border shadow-(--shadow-panel)"
            >
                <Dashboard v-if="ui.view === 'dashboard'" />
                <Projects v-else-if="ui.view === 'projects'" />
                <Sessions v-else-if="ui.view === 'sessions'" />
                <Settings v-else-if="ui.view === 'settings' || ui.view === 'providers'" />
                <Chat v-else-if="ui.view === 'chat'" />
                <Machines v-else />
            </main>
        </div>
        <CommandPalette />
        <ProjectForm />
        <NewSessionDialog />
        <RemoteFolderDialog />
    </div>
</template>
