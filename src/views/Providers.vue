<script setup lang="ts">
import { onMounted, ref } from "vue";
import ChevronDown from "~icons/lucide/chevron-down";

import ProviderPanel from "@/components/ProviderPanel.vue";
import { agentIdentity } from "@/lib/agents";
import { useAgentsStore } from "@/stores/agents";

const agents = useAgentsStore();
const open = ref<string | null>(null);

onMounted(async () => {
    await agents.load();
    open.value ??= agents.agents.find((a) => a.detection.installed)?.id ?? null;
});

function status(a: (typeof agents.agents)[number]) {
    const d = a.detection;
    if (!d.installed) return { label: "Not installed", style: "text-faint" };
    if (!d.supported) return { label: "Update required", style: "text-warn" };
    if (d.signedIn === false) return { label: "Signed out", style: "text-warn" };
    return { label: d.signedIn ? "Connected" : "Installed", style: "text-ok" };
}
</script>

<template>
    <div class="h-full overflow-y-auto px-6 py-5">
        <h1 class="text-ink text-[20px] font-semibold">Providers</h1>
        <p class="text-mut mt-1 mb-4">
            The agent CLIs on this machine. Sign-in stays with each CLI.
        </p>
        <p v-if="agents.error" role="alert" class="text-warn">{{ agents.error }}</p>
        <div v-for="a in agents.agents" :key="a.id" class="border-line rounded-card mb-3 border">
            <button
                type="button"
                class="hover:bg-panel-2 rounded-card flex w-full items-center gap-3 px-5 py-3.5 text-left"
                :aria-expanded="open === a.id"
                @click="open = open === a.id ? null : a.id"
            >
                <span class="size-2 rounded-full" :class="agentIdentity(a.id).dot" />
                <span class="text-ink font-semibold">{{ a.displayName }}</span>
                <span class="text-faint font-mono text-[12px]">{{ a.detection.version }}</span>
                <span class="ml-auto text-[12px]" :class="status(a).style">
                    {{ status(a).label }}
                </span>
                <ChevronDown
                    class="text-mut size-4"
                    :class="open === a.id && 'rotate-180'"
                    aria-hidden="true"
                />
            </button>
            <ProviderPanel v-if="open === a.id" :agent="a" class="border-line border-t" />
        </div>
    </div>
</template>
