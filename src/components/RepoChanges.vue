<script setup lang="ts">
import { computed, ref } from "vue";

import type { Selection } from "@/components/ChangesTab.vue";
import Button from "@/components/ui/Button.vue";
import Chevron from "@/components/ui/Chevron.vue";
import { textDirection } from "@/lib/direction";
import { errorMessage, ipc } from "@/lib/ipc";
import { useWorkspaceStore } from "@/stores/workspace";
import type { Change, GitAction, Repo } from "@/types/models";

const props = defineProps<{
    sessionId: string;
    repo: Repo;
    open: boolean;
    selected: Selection | null;
}>();
const emit = defineEmits<{ toggle: []; select: [file: Selection] }>();

const store = useWorkspaceStore();
const message = computed({
    get: () => store.messages[props.repo.root] ?? "",
    set: (value) => (store.messages[props.repo.root] = value),
});
const running = ref<string | null>(null);
const report = ref<{ text: string; failed: boolean } | null>(null);

async function act(action: GitAction) {
    if (running.value) return;
    running.value = action.kind;
    report.value = null;
    try {
        const said = await ipc.gitAction(props.sessionId, props.repo.root, action);
        if (action.kind === "commit") message.value = "";
        // Staging says nothing worth reading.
        if (!["stage", "unstage"].includes(action.kind)) {
            report.value = { text: said || "Done.", failed: false };
        }
    } catch (err) {
        report.value = { text: errorMessage(err), failed: true };
    } finally {
        await store.load(props.sessionId);
        running.value = null;
    }
}

/** A renamed file is two paths to git. */
const paths = (files: Change[]) =>
    files.flatMap((f) => (f.oldPath ? [f.oldPath, f.path] : [f.path]));

const groups = computed(() => [
    { staged: true, title: "Staged", files: props.repo.staged },
    { staged: false, title: "Changes", files: props.repo.unstaged },
]);
const move = (staged: boolean, files: Change[]) =>
    act({ kind: staged ? "unstage" : "stage", paths: paths(files) });

const isSelected = (file: Change, staged: boolean) =>
    props.selected?.root === props.repo.root &&
    props.selected.path === file.path &&
    props.selected.staged === staged;

const colour: Record<string, string> = { A: "text-ok", D: "text-warn", U: "text-warn" };
const name = (path: string) => path.slice(path.lastIndexOf("/") + 1);
const folder = (path: string) => path.slice(0, Math.max(0, path.lastIndexOf("/")));
</script>

<template>
    <section class="border-line border-t py-2">
        <button
            type="button"
            class="text-ink flex w-full items-center gap-2 py-1 text-left font-mono"
            :title="repo.root"
            :aria-expanded="open"
            @click="emit('toggle')"
        >
            <Chevron :open="open" />
            <span class="truncate">{{ repo.name }}</span>
            <span class="text-faint truncate text-[11px]">{{ repo.branch }}</span>
            <span class="text-faint ml-auto shrink-0 text-[11px]">
                <span v-if="repo.ahead" class="text-ok">↑{{ repo.ahead }}</span>
                <span v-if="repo.behind" class="text-warn ml-1">↓{{ repo.behind }}</span>
                <span v-if="repo.staged.length + repo.unstaged.length" class="ml-1">
                    {{ repo.staged.length + repo.unstaged.length }}
                </span>
            </span>
        </button>

        <div v-if="open" class="flex flex-col gap-2 pt-1">
            <div class="flex gap-1">
                <Button
                    v-for="kind in ['fetch', 'pull', 'push'] as const"
                    :key="kind"
                    variant="outline"
                    size="sm"
                    class="capitalize"
                    :disabled="!!running"
                    :title="
                        kind === 'pull'
                            ? 'Fast-forward only'
                            : kind === 'push' && !repo.upstream
                              ? 'Publish this branch'
                              : undefined
                    "
                    @click="act({ kind })"
                >
                    {{ running === kind ? `${kind}ing…` : kind }}
                </Button>
            </div>

            <form
                v-if="repo.staged.length"
                class="flex flex-col gap-1"
                @submit.prevent="act({ kind: 'commit', message })"
            >
                <textarea
                    v-model="message"
                    rows="2"
                    :dir="textDirection(message)"
                    placeholder="Commit message"
                    aria-label="Commit message"
                    class="border-line bg-panel-2 text-ink focus:border-ring resize-y rounded-lg border px-3 py-1.5 text-[12px] outline-none"
                />
                <Button type="submit" size="sm" :disabled="!!running || !message.trim()">
                    {{
                        running === "commit"
                            ? "Committing…"
                            : `Commit ${repo.staged.length} ${repo.staged.length === 1 ? "file" : "files"}`
                    }}
                </Button>
            </form>

            <p
                v-if="report"
                :role="report.failed ? 'alert' : 'status'"
                class="bg-code max-h-32 overflow-auto rounded-md px-2 py-1 font-mono text-[11px] whitespace-pre-wrap"
                :class="report.failed ? 'text-warn' : 'text-mut'"
                dir="ltr"
            >
                {{ report.text }}
            </p>

            <template v-for="group in groups" :key="group.title">
                <div v-if="group.files.length">
                    <div class="text-faint flex items-center justify-between text-[11px]">
                        <span>{{ group.title }} · {{ group.files.length }}</span>
                        <button
                            type="button"
                            class="hover:text-ink px-1"
                            :disabled="!!running"
                            @click="move(group.staged, group.files)"
                        >
                            {{ group.staged ? "Unstage all" : "Stage all" }}
                        </button>
                    </div>
                    <div
                        v-for="file in group.files"
                        :key="file.path"
                        class="group rounded-control flex items-center"
                        :class="
                            isSelected(file, group.staged) ? 'bg-panel-2' : 'hover:bg-panel-2/60'
                        "
                    >
                        <button
                            type="button"
                            class="flex min-w-0 flex-1 items-center gap-2 px-2 py-1 text-left"
                            :title="file.path"
                            @click="
                                emit('select', {
                                    root: repo.root,
                                    path: file.path,
                                    staged: group.staged,
                                })
                            "
                        >
                            <span
                                class="w-3 shrink-0 font-mono"
                                :class="colour[file.status] ?? 'text-mut'"
                            >
                                {{ file.status }}
                            </span>
                            <span class="min-w-0 flex-1">
                                <span class="text-ink block truncate">{{ name(file.path) }}</span>
                                <span class="text-faint block truncate text-[11px]">
                                    {{ folder(file.path) }}
                                </span>
                            </span>
                            <span class="shrink-0 font-mono text-[11px]">
                                <span v-if="file.added" class="text-ok">+{{ file.added }}</span>
                                <span v-if="file.removed" class="text-warn ml-1">
                                    −{{ file.removed }}
                                </span>
                            </span>
                        </button>
                        <button
                            type="button"
                            class="text-mut hover:text-ink px-2 text-[15px]"
                            :disabled="!!running"
                            :title="group.staged ? 'Unstage' : 'Stage'"
                            :aria-label="`${group.staged ? 'Unstage' : 'Stage'} ${file.path}`"
                            @click="move(group.staged, [file])"
                        >
                            {{ group.staged ? "−" : "+" }}
                        </button>
                    </div>
                </div>
            </template>
            <p v-if="!repo.staged.length && !repo.unstaged.length" class="text-faint text-[12px]">
                Nothing uncommitted.
            </p>
        </div>
    </section>
</template>
