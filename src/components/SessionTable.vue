<script setup lang="ts">
import StatusPill from "@/components/StatusPill.vue";
import Button from "@/components/ui/Button.vue";
import { agentIdentity } from "@/lib/agents";
import { relativeTime } from "@/lib/format";
import { useSessionsStore } from "@/stores/sessions";
import { useUiStore } from "@/stores/ui";

const store = useSessionsStore();
const ui = useUiStore();
</script>

<template>
    <div v-if="store.sessions.length === 0" class="flex flex-col items-start gap-3 py-3">
        <p class="text-mut">No sessions yet. A session is one conversation with an agent.</p>
        <Button variant="outline" size="sm" @click="ui.newSessionFor = ''">New session</Button>
    </div>
    <table v-else class="w-full text-left">
        <thead class="text-faint text-[12px]">
            <tr class="border-line border-b">
                <th class="py-2 pl-3 font-medium">Session</th>
                <th class="font-medium">Agent</th>
                <th class="font-medium">Status</th>
                <th class="pr-3 text-right font-medium">Last activity</th>
            </tr>
        </thead>
        <tbody>
            <tr
                v-for="session in store.sessions"
                :key="session.id"
                class="border-line hover:bg-panel-2 cursor-pointer border-b"
                @click="ui.openSession(session.id)"
            >
                <td class="py-2.5 pl-3">
                    <!-- Keyboard access; its click bubbles to the row. -->
                    <button type="button" class="text-ink" dir="auto">
                        {{ session.title }}
                    </button>
                    <div class="text-mut text-[12px]">{{ session.projectName }}</div>
                </td>
                <td>
                    <span class="inline-flex items-center gap-2">
                        <span
                            class="size-1.5 rounded-full"
                            :class="agentIdentity(session.agent).dot"
                        />
                        {{ agentIdentity(session.agent).name }}
                    </span>
                </td>
                <td><StatusPill :state="session.state" /></td>
                <td class="text-faint pr-3 text-right font-mono text-[12px]">
                    {{ relativeTime(session.lastActivityAt) }}
                </td>
            </tr>
        </tbody>
    </table>
</template>
