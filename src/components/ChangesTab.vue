<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";

import DiffView from "@/components/DiffView.vue";
import RepoChanges from "@/components/RepoChanges.vue";
import Button from "@/components/ui/Button.vue";
import { errorMessage, ipc } from "@/lib/ipc";
import { useWorkspaceStore } from "@/stores/workspace";
import type { FileText, Repo } from "@/types/models";

export interface Selection {
    root: string;
    path: string;
    staged: boolean;
}

const props = defineProps<{ sessionId: string }>();
const store = useWorkspaceStore();
const workspace = computed(() => store.entry(props.sessionId));
const repos = computed(() => workspace.value.repos ?? []);
const closed = reactive(new Set<string>());

const selected = ref<Selection | null>(null);
const diff = ref<FileText | null>(null);
const error = ref<string | null>(null);

async function show() {
    const file = selected.value;
    if (!file) return;
    try {
        const answer = await ipc.fileDiff(props.sessionId, file.root, file.path, file.staged);
        if (selected.value !== file) return;
        diff.value = answer;
        error.value = null;
    } catch (err) {
        error.value = errorMessage(err);
    }
}
function select(file: Selection) {
    selected.value = file;
    diff.value = null;
    void show();
}

const files = (repo: Repo): Selection[] =>
    [
        ...repo.staged.map((f) => ({ path: f.path, staged: true })),
        ...repo.unstaged.map((f) => ({ path: f.path, staged: false })),
    ].map((f) => ({ ...f, root: repo.root }));

watch(
    repos,
    (list) => {
        const all = list.flatMap(files);
        const current = selected.value;
        const same = all.filter((f) => f.root === current?.root && f.path === current.path);
        // The file may have changed again, or moved between staged and not.
        const still = same.find((f) => f.staged === current?.staged) ?? same[0];
        if (still) return select(still);
        selected.value = null;
        diff.value = null;
        if (all.length) select(all[0]);
    },
    { immediate: true },
);

function toggle(root: string) {
    if (!closed.delete(root)) closed.add(root);
}
</script>

<template>
    <div class="flex h-full min-h-0">
        <aside class="border-line flex w-80 shrink-0 flex-col overflow-y-auto border-r p-3">
            <div class="flex items-center justify-between pb-2">
                <span class="text-faint text-[12px]">
                    {{ repos.length }} {{ repos.length === 1 ? "repository" : "repositories" }}
                </span>
                <Button
                    variant="ghost"
                    size="sm"
                    :disabled="workspace.loading"
                    @click="store.load(sessionId)"
                >
                    {{ workspace.loading ? "Reading…" : "Refresh" }}
                </Button>
            </div>
            <p v-if="workspace.error" role="alert" class="text-warn">{{ workspace.error }}</p>
            <p v-else-if="workspace.repos && !repos.length" class="text-faint">
                This session has not changed any repository yet.
            </p>
            <RepoChanges
                v-for="repo in repos"
                :key="repo.root"
                :session-id="sessionId"
                :repo="repo"
                :open="!closed.has(repo.root)"
                :selected="selected"
                @toggle="toggle(repo.root)"
                @select="select"
            />
        </aside>
        <div class="min-w-0 flex-1 overflow-auto">
            <p v-if="error" role="alert" class="text-warn px-4 py-3">{{ error }}</p>
            <DiffView v-else-if="diff" :diff="diff" />
        </div>
    </div>
</template>
