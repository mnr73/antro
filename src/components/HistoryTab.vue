<script setup lang="ts">
import { computed, ref, watch } from "vue";

import DiffView from "@/components/DiffView.vue";
import Button from "@/components/ui/Button.vue";
import { addCommits, edgePath, newGraph, openEdges } from "@/lib/graph";
import { errorMessage, ipc } from "@/lib/ipc";
import { useWorkspaceStore } from "@/stores/workspace";
import type { Commit, FileText } from "@/types/models";

const props = defineProps<{ sessionId: string }>();
const store = useWorkspaceStore();
const repos = computed(() => store.entry(props.sessionId).repos ?? []);
const chosen = ref("");
const root = computed(
    () => (repos.value.find((r) => r.root === chosen.value) ?? repos.value[0])?.root,
);

const PAGE = 300;
const ROW = 44;
const LANE = 14;
const COLOURS = [
    "#f2b94b",
    "#4f8ff7",
    "#45c46b",
    "#c77dff",
    "#f0699a",
    "#2ec4c4",
    "#7cc46b",
    "#9aa5b8",
];
const limit = ref(PAGE);
const commits = ref<Commit[]>([]);
const graph = computed(() => {
    const state = newGraph();
    addCommits(state, commits.value);
    const edges = [...state.graph.edges, ...openEdges(state)];
    return {
        nodes: state.graph.nodes,
        width: state.graph.width * LANE,
        paths: edges.map((e) => ({ d: edgePath(e, ROW, LANE), color: COLOURS[e.color] })),
    };
});
const selected = ref<Commit | null>(null);
const diff = ref<FileText | null>(null);
const error = ref<string | null>(null);

async function select(commit: Commit) {
    selected.value = commit;
    diff.value = null;
    try {
        const answer = await ipc.commitDiff(props.sessionId, root.value!, commit.hash);
        if (selected.value === commit) diff.value = answer;
    } catch (err) {
        error.value = errorMessage(err);
    }
}

// `repos` is replaced on every reload, which also picks up new commits.
watch(
    [root, repos, limit],
    async () => {
        const at = root.value;
        if (!at) return;
        try {
            const log = await ipc.repoCommits(props.sessionId, at, limit.value);
            if (at !== root.value) return;
            commits.value = log;
            error.value = null;
            const kept = log.find((c) => c.hash === selected.value?.hash);
            if (kept) selected.value = kept;
            else if (log.length) void select(log[0]);
        } catch (err) {
            error.value = errorMessage(err);
        }
    },
    { immediate: true },
);

const when = (time: number) =>
    new Date(time).toLocaleString("en-GB", { dateStyle: "medium", timeStyle: "short" });
</script>

<template>
    <div class="flex h-full min-h-0">
        <aside class="border-line flex w-[460px] shrink-0 flex-col border-r">
            <div v-if="repos.length > 1" class="border-line border-b p-3">
                <select
                    :value="root"
                    aria-label="Repository"
                    class="border-line bg-panel-2 text-ink w-full rounded-lg border px-3 py-1.5"
                    @change="chosen = ($event.target as HTMLSelectElement).value"
                >
                    <option v-for="r in repos" :key="r.root" :value="r.root">{{ r.name }}</option>
                </select>
            </div>
            <div class="min-h-0 flex-1 overflow-y-auto">
                <p v-if="!repos.length" class="text-faint p-4">
                    This session has not changed any repository yet.
                </p>
                <div v-show="repos.length" class="flex">
                    <svg
                        class="shrink-0"
                        :width="graph.width"
                        :height="commits.length * ROW"
                        aria-hidden="true"
                    >
                        <path
                            v-for="(path, i) in graph.paths"
                            :key="i"
                            :d="path.d"
                            :stroke="path.color"
                            fill="none"
                            stroke-width="1.6"
                        />
                        <circle
                            v-for="(node, i) in graph.nodes"
                            :key="i"
                            :cx="LANE / 2 + node.lane * LANE"
                            :cy="i * ROW + ROW / 2"
                            r="4"
                            :stroke="COLOURS[node.color]"
                            :fill="node.merge ? 'var(--color-panel)' : COLOURS[node.color]"
                            stroke-width="1.6"
                        />
                    </svg>
                    <div class="min-w-0 flex-1">
                        <button
                            v-for="c in commits"
                            :key="c.hash"
                            type="button"
                            class="border-line block w-full overflow-hidden border-b px-3 text-left"
                            :style="{ height: `${ROW}px` }"
                            :class="
                                selected?.hash === c.hash ? 'bg-panel-2' : 'hover:bg-panel-2/60'
                            "
                            :title="c.subject"
                            @click="select(c)"
                        >
                            <span class="flex items-center gap-1.5">
                                <span
                                    v-for="name in c.refs.split(', ').filter(Boolean)"
                                    :key="name"
                                    class="border-line-2 text-claude max-w-40 shrink-0 truncate rounded border px-1 font-mono text-[10px]"
                                >
                                    {{ name.replace("HEAD -> ", "") }}
                                </span>
                                <span class="text-ink truncate" dir="auto">{{ c.subject }}</span>
                            </span>
                            <span class="text-faint flex gap-2 text-[11px] whitespace-nowrap">
                                <span class="font-mono">{{ c.hash.slice(0, 7) }}</span>
                                <span class="truncate">{{ c.author }}</span>
                                <span>{{ when(c.time) }}</span>
                                <span v-if="c.inSession" class="text-ok">this session</span>
                            </span>
                        </button>
                    </div>
                </div>
                <Button
                    v-if="commits.length >= limit"
                    variant="ghost"
                    size="sm"
                    class="m-2"
                    @click="limit += PAGE"
                >
                    Load more
                </Button>
            </div>
        </aside>
        <div class="min-w-0 flex-1 overflow-auto">
            <p v-if="error" role="alert" class="text-warn px-4 py-3">{{ error }}</p>
            <DiffView v-else-if="diff && repos.length" :diff="diff" />
        </div>
    </div>
</template>
