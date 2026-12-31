<script setup lang="ts">
import { watchDebounced } from "@vueuse/core";
import { computed, onMounted, onUnmounted, reactive, ref, useTemplateRef } from "vue";

import Button from "@/components/ui/Button.vue";
import Chevron from "@/components/ui/Chevron.vue";
import { errorMessage, ipc } from "@/lib/ipc";
import { pathReference } from "@/lib/reference";
import { type TreeRow, treeRows } from "@/lib/tree";
import type { DirEntry, FileMatch, FileText } from "@/types/models";

const props = defineProps<{ sessionId: string }>();
/** A path to put in the message being written. */
const emit = defineEmits<{ insert: [path: string] }>();

const roots = ref<string[]>([]);
/** Folders listed so far, and folders shown open; both keyed by root and path. */
const listings = reactive<Record<string, DirEntry[]>>({});
const open = reactive(new Set<string>());
const error = ref<string | null>(null);
const query = ref("");
const matches = ref<FileMatch[] | null>(null);
const key = (root: string, path: string) => `${root}\n${path}`;

async function list(root: string, path: string) {
    try {
        listings[key(root, path)] = await ipc.listDir(props.sessionId, root, path);
        error.value = null;
    } catch (err) {
        error.value = errorMessage(err);
    }
}

async function load() {
    try {
        const first = roots.value.length === 0;
        roots.value = await ipc.fileRoots(props.sessionId);
        // Only the working folder starts open.
        if (first) open.add(key(roots.value[0], ""));
        await Promise.all(
            [...open].map((k) => {
                const [root, path] = k.split("\n");
                return list(root, path);
            }),
        );
    } catch (err) {
        error.value = errorMessage(err);
    }
}
onMounted(load);

function toggle(root: string, path: string) {
    const id = key(root, path);
    if (open.delete(id)) return;
    open.add(id);
    void list(root, path);
}

watchDebounced(
    query,
    async (value) => {
        if (!value.trim()) return (matches.value = null);
        try {
            const found = await ipc.searchFiles(props.sessionId, value);
            if (value === query.value) matches.value = found;
        } catch (err) {
            error.value = errorMessage(err);
        }
    },
    { debounce: 250 },
);

const folderName = (root: string) => root.slice(root.lastIndexOf("/") + 1);
const sections = computed(() => {
    if (matches.value && query.value.trim()) {
        return roots.value.map((root) => ({
            root,
            name: folderName(root),
            open: true,
            rows: matches
                .value!.filter((m) => m.root === root)
                .map((m): TreeRow => ({ path: m.path, name: m.path, depth: 0, dir: false })),
        }));
    }
    return roots.value.map((root) => ({
        root,
        name: folderName(root),
        open: open.has(key(root, "")),
        rows: open.has(key(root, ""))
            ? treeRows(
                  (path) => listings[key(root, path)],
                  (path) => open.has(key(root, path)),
              )
            : [],
    }));
});

const reference = (root: string, path: string) => pathReference(`${root}/${path}`);

/*
 * Dragging is done with the pointer: the window's own drag and drop is left to Tauri, which is
 * the only way to learn the path of a file dropped from a file manager.
 */
const dragging = ref<{ label: string; x: number; y: number } | null>(null);
/** The click that ends a drag must not open the file. */
let dragged = false;
let stopDrag = () => {};
onUnmounted(() => stopDrag());

function press(e: PointerEvent, root: string, row: TreeRow) {
    dragged = false;
    if (e.button !== 0) return;
    const start = { x: e.clientX, y: e.clientY };
    const move = (at: PointerEvent) => {
        if (!dragged && Math.hypot(at.clientX - start.x, at.clientY - start.y) < 6) return;
        dragged = true;
        dragging.value = { label: row.name, x: at.clientX, y: at.clientY };
    };
    const up = (at: PointerEvent) => {
        stopDrag();
        const under = document.elementFromPoint(at.clientX, at.clientY);
        if (dragged && under?.closest("[data-drop-message]")) {
            emit("insert", reference(root, row.path));
        }
    };
    stopDrag = () => {
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", up);
        window.removeEventListener("pointercancel", stopDrag);
        dragging.value = null;
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", stopDrag);
}

const viewer = useTemplateRef("viewer");
const viewing = ref<{ root: string; path: string; file: FileText } | null>(null);
async function view(root: string, path: string) {
    try {
        const file = await ipc.readFile(props.sessionId, root, path);
        viewing.value = { root, path, file };
        viewer.value?.showModal();
    } catch (err) {
        error.value = errorMessage(err);
    }
}
function click(e: MouseEvent, root: string, row: TreeRow) {
    if (dragged) return;
    if (e.ctrlKey || e.metaKey) emit("insert", reference(root, row.path));
    else if (row.dir) toggle(root, row.path);
    else void view(root, row.path);
}
</script>

<template>
    <aside class="border-line flex w-72 shrink-0 flex-col border-l" aria-label="Files">
        <div class="border-line flex items-center gap-1 border-b p-2">
            <input
                v-model="query"
                type="search"
                placeholder="Search files…"
                aria-label="Search files"
                class="border-line bg-panel-2 text-ink min-w-0 flex-1 rounded-lg border px-3 py-1.5 text-[12px]"
            />
            <Button variant="ghost" size="sm" @click="load">Refresh</Button>
        </div>
        <div class="min-h-0 flex-1 overflow-y-auto p-2 text-[12px]" dir="ltr">
            <p v-if="error" role="alert" class="text-warn">{{ error }}</p>
            <p v-if="matches && !matches.length && query.trim()" class="text-faint">No match.</p>
            <section v-for="section in sections" :key="section.root">
                <button
                    type="button"
                    class="text-faint hover:text-ink flex w-full items-center gap-1.5 px-1 py-1 text-left font-mono"
                    :title="section.root"
                    :aria-expanded="section.open"
                    @click="toggle(section.root, '')"
                >
                    <Chevron :open="section.open" />
                    <span class="truncate">{{ section.name }}</span>
                </button>
                <div
                    v-for="row in section.rows"
                    :key="row.path"
                    class="group rounded-control hover:bg-panel-2 flex items-center select-none"
                    @pointerdown="press($event, section.root, row)"
                >
                    <button
                        type="button"
                        class="flex min-w-0 flex-1 items-center gap-1.5 py-0.5 text-left"
                        :style="{ paddingLeft: `${4 + row.depth * 12}px` }"
                        :title="`${row.path} — Ctrl+click adds it to the message`"
                        :aria-expanded="row.dir ? open.has(key(section.root, row.path)) : undefined"
                        @click="click($event, section.root, row)"
                    >
                        <Chevron
                            :open="open.has(key(section.root, row.path))"
                            :class="!row.dir && 'invisible'"
                        />
                        <span class="truncate" :class="row.dir ? 'text-ink' : 'text-body'">
                            {{ row.name }}
                        </span>
                    </button>
                    <button
                        type="button"
                        class="text-mut hover:text-ink px-2 opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
                        :aria-label="`Add ${row.path} to the message`"
                        title="Add to the message"
                        @pointerdown.stop
                        @click="emit('insert', reference(section.root, row.path))"
                    >
                        +
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="dragging"
            class="bg-panel-2 border-ring text-ink pointer-events-none fixed z-50 rounded-lg border px-2 py-1 font-mono text-[12px]"
            :style="{ left: `${dragging.x + 12}px`, top: `${dragging.y + 8}px` }"
        >
            {{ dragging.label }}
        </div>

        <dialog
            ref="viewer"
            class="bg-panel border-line-2 rounded-card w-[min(900px,calc(100vw-48px))] border p-0 backdrop:bg-black/60"
        >
            <div v-if="viewing" dir="ltr">
                <header class="border-line flex items-center gap-2 border-b px-4 py-2">
                    <span class="text-ink min-w-0 flex-1 truncate font-mono">
                        {{ viewing.path }}
                    </span>
                    <Button
                        variant="ghost"
                        size="sm"
                        @click="
                            emit('insert', reference(viewing.root, viewing.path));
                            viewer?.close();
                        "
                    >
                        Add to message
                    </Button>
                    <Button variant="ghost" size="sm" @click="viewer?.close()">Close</Button>
                </header>
                <p v-if="viewing.file.binary" class="text-faint px-4 py-3">
                    This is not a text file.
                </p>
                <pre
                    v-else
                    class="bg-code max-h-[70vh] overflow-auto px-4 py-3 font-mono text-[12px]"
                    >{{ viewing.file.content }}</pre>
                <p v-if="viewing.file.truncated" class="text-warn px-4 py-2">
                    Too large; only the start is shown.
                </p>
            </div>
        </dialog>
    </aside>
</template>
