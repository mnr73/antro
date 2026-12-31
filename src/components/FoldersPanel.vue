<script setup lang="ts">
import { ref } from "vue";

import CopyButton from "@/components/CopyButton.vue";
import FolderPicker from "@/components/FolderPicker.vue";
import Button from "@/components/ui/Button.vue";
import { errorMessage, ipc } from "@/lib/ipc";
import type { LinkedFolder, SessionFolder } from "@/types/models";

const props = defineProps<{
    sessionId: string;
    folders: SessionFolder[];
    /** The agent can work in more than one folder. */
    canAttach: boolean;
    busy: boolean;
}>();
const emit = defineEmits<{ changed: [] }>();

const working = ref<string | null>(null);
const message = ref<string | null>(null);

async function act(what: string, action: () => Promise<string | null | void>) {
    working.value = what;
    message.value = null;
    try {
        message.value = (await action()) ?? null;
    } catch (err) {
        message.value = errorMessage(err);
    } finally {
        working.value = null;
        emit("changed");
    }
}
const attach = (folder: LinkedFolder) =>
    act("Attaching…", () => ipc.attachFolder(props.sessionId, folder));
const detach = (path: string) => act("Detaching…", () => ipc.detachFolder(props.sessionId, path));
</script>

<template>
    <aside
        class="border-line flex w-80 shrink-0 flex-col overflow-y-auto border-l"
        aria-label="Folders"
    >
        <h2 class="border-line text-ink border-b px-3 py-2 font-semibold">Folders</h2>
        <ul>
            <li v-for="f in folders" :key="f.repoPath" class="border-line border-b px-3 py-2">
                <div class="flex items-center gap-2">
                    <span class="text-ink min-w-0 flex-1 truncate">
                        {{ f.repoPath.split("/").at(-1) }}
                    </span>
                    <span class="border-line-2 text-faint rounded-full border px-2 text-[11px]">
                        {{ f.role === "project" ? "project" : "attached" }}
                    </span>
                    <Button
                        v-if="f.role === 'linked'"
                        variant="ghost"
                        size="sm"
                        :disabled="busy || !!working"
                        @click="detach(f.repoPath)"
                    >
                        Detach
                    </Button>
                </div>
                <p class="text-faint mt-1 font-mono text-[11px] break-all" dir="ltr">
                    {{ f.repoPath }}
                </p>
                <div v-if="f.worktreePath" class="bg-code mt-2 rounded-md px-2 py-1" dir="ltr">
                    <p class="text-claude font-mono text-[11px]">worktree · {{ f.branch }}</p>
                    <p class="text-mut font-mono text-[11px] break-all">{{ f.worktreePath }}</p>
                    <CopyButton :text="f.worktreePath" label="Copy path" />
                </div>
            </li>
        </ul>
        <div class="p-3">
            <FolderPicker
                v-if="canAttach"
                label="Attach folder"
                :disabled="busy || !!working"
                @add="attach"
            />
            <p v-else class="text-faint text-[12px]">This agent works in one folder only.</p>
            <p v-if="working" class="text-faint mt-2 animate-pulse text-[12px]">{{ working }}</p>
            <p
                v-if="message"
                role="alert"
                class="text-warn mt-2 text-[12px] whitespace-pre-wrap"
                dir="auto"
            >
                {{ message }}
            </p>
        </div>
    </aside>
</template>
