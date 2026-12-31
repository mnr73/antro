<script setup lang="ts">
import { computed, ref } from "vue";

import AppearanceSettings from "@/components/AppearanceSettings.vue";
import PermissionLog from "@/components/PermissionLog.vue";
import SkillSettings from "@/components/SkillSettings.vue";
import SoundSettings from "@/components/SoundSettings.vue";
import UpdateSettings from "@/components/UpdateSettings.vue";
import Button from "@/components/ui/Button.vue";
import { errorMessage, ipc } from "@/lib/ipc";
import { useEventsStore } from "@/stores/events";
import { type SettingsSection, useUiStore } from "@/stores/ui";
import Providers from "@/views/Providers.vue";

const ui = useUiStore();
const events = useEventsStore();
const error = ref<string | null>(null);
const version = __APP_VERSION__;

const SECTIONS: Record<SettingsSection, { title: string; about: string }> = {
    general: { title: "General", about: "Updates, and the background core that runs the agents." },
    appearance: { title: "Appearance", about: "Theme and text size." },
    sounds: { title: "Sounds", about: "What you hear while this window is open." },
    skills: {
        title: "Skills",
        about: "Folders with SKILL.md files, so you can ask an agent to read them.",
    },
    providers: {
        title: "Providers",
        about: "The agent CLIs on this machine. Sign-in stays with each CLI.",
    },
    permissions: { title: "Permissions", about: "What agents asked to do and what was decided." },
};

/** The rail's Providers button is a way into the same section. */
const section = computed(() => (ui.view === "providers" ? "providers" : ui.settingsSection));
function open(key: SettingsSection) {
    ui.settingsSection = key;
    ui.view = key === "providers" ? "providers" : "settings";
}

const confirming = ref(false);
async function restartCore() {
    if (!confirming.value) {
        confirming.value = true;
        return;
    }
    confirming.value = false;
    error.value = null;
    try {
        await ipc.restartCore();
    } catch (err) {
        error.value = errorMessage(err);
    }
}

async function sendTestEvent() {
    error.value = null;
    try {
        await ipc.emitTestEvent(`ping ${new Date().toLocaleTimeString()}`);
    } catch (err) {
        error.value = errorMessage(err);
    }
}
</script>

<template>
    <div class="flex h-full">
        <nav
            class="border-line flex w-48 shrink-0 flex-col gap-0.5 overflow-y-auto border-r p-3"
            aria-label="Settings"
        >
            <h1 class="text-ink px-3 pt-1 pb-3 text-[18px] font-semibold">Settings</h1>
            <button
                v-for="(s, key) in SECTIONS"
                :key="key"
                type="button"
                class="rounded-control px-3 py-2 text-left"
                :class="section === key ? 'bg-panel-2 text-ink' : 'text-mut hover:text-ink'"
                :aria-current="section === key ? 'page' : undefined"
                @click="open(key)"
            >
                {{ s.title }}
            </button>
            <p class="text-faint mt-auto px-3 font-mono text-[11px]">Antro {{ version }}</p>
        </nav>

        <div class="min-w-0 flex-1 overflow-y-auto px-8 py-6">
            <div class="max-w-[760px]">
                <h2 class="text-ink text-[18px] font-semibold">{{ SECTIONS[section].title }}</h2>
                <p class="text-mut mt-1 mb-5">{{ SECTIONS[section].about }}</p>

                <AppearanceSettings v-if="section === 'appearance'" />
                <SoundSettings v-else-if="section === 'sounds'" />
                <SkillSettings v-else-if="section === 'skills'" />
                <Providers v-else-if="section === 'providers'" />
                <PermissionLog v-else-if="section === 'permissions'" />
                <div v-else class="flex flex-col gap-6">
                    <UpdateSettings />
                    <div class="border-line border-t pt-4">
                        <p class="text-mut mb-2">
                            Agents keep working after this window closes. The core exits on its own
                            after ten idle minutes.
                        </p>
                        <Button variant="outline" size="sm" @click="restartCore">
                            {{
                                confirming
                                    ? "Click again to stop all agents"
                                    : "Stop agents and restart core"
                            }}
                        </Button>
                    </div>
                    <div class="border-line border-t pt-4">
                        <p class="text-mut mb-2">
                            Send an event through the core and back to this window.
                        </p>
                        <Button variant="outline" size="sm" @click="sendTestEvent">
                            Send test event
                        </Button>
                        <p v-if="events.lastLog" class="text-ok mt-2 font-mono text-[12px]">
                            received · {{ events.lastLog.source }} · {{ events.lastLog.message }}
                        </p>
                    </div>
                    <p v-if="error" role="alert" class="text-warn">{{ error }}</p>
                </div>
            </div>
        </div>
    </div>
</template>
