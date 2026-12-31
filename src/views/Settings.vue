<script setup lang="ts">
import { ref } from "vue";

import PermissionLog from "@/components/PermissionLog.vue";
import SkillSettings from "@/components/SkillSettings.vue";
import SoundSettings from "@/components/SoundSettings.vue";
import Button from "@/components/ui/Button.vue";
import { errorMessage, ipc } from "@/lib/ipc";
import { useEventsStore } from "@/stores/events";

const events = useEventsStore();
const error = ref<string | null>(null);
const version = __APP_VERSION__;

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
    <div class="h-full overflow-y-auto px-6 py-5">
        <h1 class="text-ink text-[20px] font-semibold">Settings</h1>
        <p class="text-faint mt-1 font-mono text-[12px]">Antro {{ version }}</p>

        <section class="border-line mt-5 border-t pt-4">
            <h2 class="text-ink font-semibold">Event bus</h2>
            <p class="text-mut my-2">Send an event through the core and back to this window.</p>
            <Button variant="outline" size="sm" @click="sendTestEvent">Send test event</Button>
            <p v-if="error" role="alert" class="text-warn mt-2">{{ error }}</p>
            <p v-else-if="events.lastLog" class="text-ok mt-2 font-mono text-[12px]">
                received · {{ events.lastLog.source }} · {{ events.lastLog.message }}
            </p>
        </section>

        <SkillSettings />
        <SoundSettings />

        <section class="border-line mt-5 border-t pt-4">
            <h2 class="text-ink font-semibold">Background core</h2>
            <p class="text-mut my-2">
                Agents keep working after this window closes. The core exits on its own after ten
                idle minutes.
            </p>
            <Button variant="outline" size="sm" @click="restartCore">
                {{ confirming ? "Click again to stop all agents" : "Stop agents and restart core" }}
            </Button>
        </section>

        <section class="border-line mt-5 border-t pt-4">
            <h2 class="text-ink mb-2 font-semibold">Permission log</h2>
            <PermissionLog />
        </section>
    </div>
</template>
