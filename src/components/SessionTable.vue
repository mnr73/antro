<script setup lang="ts">
import { onClickOutside, useEventListener } from "@vueuse/core";
import { ref, useTemplateRef } from "vue";
import More from "~icons/lucide/ellipsis";

import StatusPill from "@/components/StatusPill.vue";
import TitleInput from "@/components/TitleInput.vue";
import Button from "@/components/ui/Button.vue";
import { agentIdentity } from "@/lib/agents";
import { relativeTime } from "@/lib/format";
import { errorMessage } from "@/lib/ipc";
import { useLoginsStore } from "@/stores/logins";
import { useSessionsStore } from "@/stores/sessions";
import { useUiStore } from "@/stores/ui";

const store = useSessionsStore();
const ui = useUiStore();
const logins = useLoginsStore();

const menuFor = ref<string | null>(null);
const renaming = ref<string | null>(null);
const error = ref<string | null>(null);
const menu = useTemplateRef<HTMLElement[]>("menu");

onClickOutside(
    () => menu.value?.[0],
    () => (menuFor.value = null),
);
useEventListener("keydown", (e: KeyboardEvent) => {
    if (e.key === "Escape") menuFor.value = null;
});

async function rename(id: string, title: string) {
    renaming.value = null;
    error.value = null;
    try {
        await store.rename(id, title);
    } catch (err) {
        error.value = errorMessage(err);
    }
}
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
                <th class="w-10"><span class="sr-only">Actions</span></th>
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
                    <TitleInput
                        v-if="renaming === session.id"
                        :title="session.title"
                        @save="(title) => rename(session.id, title)"
                        @cancel="renaming = null"
                    />
                    <!-- Keyboard access; its click bubbles to the row. -->
                    <button v-else type="button" class="text-ink" dir="auto">
                        {{ session.title }}
                    </button>
                    <div class="text-mut text-[12px]">
                        {{ session.projectName }}
                        <span v-if="logins.label(session.agent, session.accountId)">
                            · {{ logins.label(session.agent, session.accountId) }}
                        </span>
                    </div>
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
                <td class="pr-1 text-right" @click.stop>
                    <div class="relative inline-block">
                        <button
                            type="button"
                            class="text-faint hover:text-ink hover:bg-panel rounded-md p-1.5"
                            :aria-label="`Actions for ${session.title}`"
                            :aria-expanded="menuFor === session.id"
                            @click="menuFor = menuFor === session.id ? null : session.id"
                        >
                            <More class="size-4" />
                        </button>
                        <div
                            v-if="menuFor === session.id"
                            ref="menu"
                            class="bg-panel border-line-2 rounded-card absolute top-full right-0 z-10 w-36 border p-1 text-left"
                        >
                            <button
                                type="button"
                                class="text-ink hover:bg-panel-2 w-full rounded-md px-3 py-1.5 text-left"
                                @click="((renaming = session.id), (menuFor = null))"
                            >
                                Rename
                            </button>
                        </div>
                    </div>
                </td>
            </tr>
        </tbody>
    </table>
    <p v-if="error" role="alert" class="text-warn py-1">{{ error }}</p>
</template>
