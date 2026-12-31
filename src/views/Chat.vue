<script setup lang="ts">
import { useDocumentVisibility, useIntervalFn, useTextareaAutosize } from "@vueuse/core";
import {
    computed,
    nextTick,
    onMounted,
    onUnmounted,
    reactive,
    ref,
    useTemplateRef,
    watch,
} from "vue";

import ApprovalCard from "@/components/ApprovalCard.vue";
import ChangesTab from "@/components/ChangesTab.vue";
import ChatMinimap from "@/components/ChatMinimap.vue";
import CopyButton from "@/components/CopyButton.vue";
import DetailsTab from "@/components/DetailsTab.vue";
import FilesPanel from "@/components/FilesPanel.vue";
import FoldersPanel from "@/components/FoldersPanel.vue";
import HistoryTab from "@/components/HistoryTab.vue";
import ModelPicker from "@/components/ModelPicker.vue";
import SkillsPanel from "@/components/SkillsPanel.vue";
import StatusPill from "@/components/StatusPill.vue";
import TitleInput from "@/components/TitleInput.vue";
import ToolCard from "@/components/ToolCard.vue";
import UsageBadges from "@/components/UsageBadges.vue";
import UsedSkillsPanel, { type UsedSkill } from "@/components/UsedSkillsPanel.vue";
import Button from "@/components/ui/Button.vue";
import { agentIdentity } from "@/lib/agents";
import { textDirection } from "@/lib/direction";
import { errorMessage, ipc, onFilesDropped, openExternal } from "@/lib/ipc";
import { renderMarkdown } from "@/lib/markdown";
import { pathReference } from "@/lib/reference";
import { splitSkills, withSkills } from "@/lib/skills";
import { useAccountStore } from "@/stores/account";
import { useAgentsStore } from "@/stores/agents";
import { useChatStore } from "@/stores/chat";
import { useLoginsStore } from "@/stores/logins";
import { usePermissionsStore } from "@/stores/permissions";
import { useSessionsStore } from "@/stores/sessions";
import { useSkillsStore } from "@/stores/skills";
import { useUiStore } from "@/stores/ui";
import { useWorkspaceStore } from "@/stores/workspace";
import type { Approval, SessionFolder, SkillActivity } from "@/types/models";

const ui = useUiStore();
const sessions = useSessionsStore();
const chat = useChatStore();
const agents = useAgentsStore();
const permissions = usePermissionsStore();
const scroller = useTemplateRef("scroller");

const session = computed(() => sessions.sessions.find((s) => s.id === ui.activeSessionId));
const entries = computed(() => chat.transcripts[ui.activeSessionId ?? ""] ?? []);
const busy = computed(() => sessions.isBusy(session.value?.state ?? ""));
const requests = computed(() => permissions.forSession(ui.activeSessionId ?? ""));
const resumable = computed(
    () =>
        !!session.value?.nativeSessionId &&
        agents.byId(session.value.agent)?.capabilities.resume === true &&
        (session.value.state === "stopped" || session.value.state === "failed"),
);
const error = ref<string | null>(null);
const draft = computed({
    get: () => chat.drafts[ui.activeSessionId ?? ""] ?? "",
    set: (value) => (chat.drafts[ui.activeSessionId ?? ""] = value),
});
const confirmingDelete = ref(false);

const workspace = useWorkspaceStore();
const TABS = { chat: "Chat", details: "Details", changes: "Changes", history: "Graph" } as const;
const tab = ref<keyof typeof TABS>("chat");
/** The one side panel that is open. */
const panel = ref<"files" | "skills" | "used" | "folders" | null>(null);
const togglePanel = (name: NonNullable<typeof panel.value>) =>
    (panel.value = panel.value === name ? null : name);
const changeCount = computed(() =>
    (workspace.entry(ui.activeSessionId ?? "").repos ?? []).reduce(
        (n, r) => n + r.staged.length + r.unstaged.length,
        0,
    ),
);
// The disk is read when a session opens, when a turn ends and when a tab is opened.
watch(
    [() => ui.activeSessionId, busy, tab],
    ([id, working]) => {
        if (id && !working) void workspace.load(id);
    },
    { immediate: true },
);

/** Puts paths where the reader can finish the sentence around them. */
function insert(...paths: string[]) {
    tab.value = "chat";
    const gap = draft.value && !/\s$/.test(draft.value) ? " " : "";
    draft.value += `${gap}${paths.join(" ")} `;
}

let unlisten = () => {};
let gone = false;
onMounted(async () => {
    const stop = await onFilesDropped((paths) => {
        if (session.value) insert(...paths.map(pathReference));
    });
    if (gone) stop();
    else unlisten = stop;
});
onUnmounted(() => {
    gone = true;
    unlisten();
});

/** The composer grows with its text, up to the height its class allows. */
const composer = useTemplateRef("composer");
const { triggerResize } = useTextareaAutosize({
    element: computed(() => composer.value ?? undefined),
    input: draft,
});
// A hidden textarea has no height to measure.
watch(tab, () => nextTick(triggerResize));

const skills = useSkillsStore();
const activity = computed(() => skills.activity[ui.activeSessionId ?? ""] ?? []);
const activityByCall = computed(() => {
    const calls = new Map<string, SkillActivity[]>();
    for (const a of activity.value) calls.set(a.callId, [...(calls.get(a.callId) ?? []), a]);
    return calls;
});
/** Every skill the session used, writing outranking reading. */
const used = computed(() => {
    const found = new Map<string, UsedSkill>();
    for (const { name, path, action } of activity.value) {
        if (found.get(name)?.action !== "written") found.set(name, { name, path, action });
    }
    return [...found.values()];
});
const finished = computed(
    () => entries.value.filter((e) => e.kind === "tool" && e.status !== "running").length,
);
watch(
    [() => ui.activeSessionId, finished, () => skills.folders],
    ([id]) => {
        if (id) void skills.loadActivity(id);
    },
    { immediate: true },
);
void skills.load();
watch(
    () => session.value?.projectId,
    (id) => {
        if (id) void skills.loadDefaults(id);
    },
    { immediate: true },
);

/** The project's defaults apply to a new session until the reader changes the choice. */
const selectedSkills = computed(() => {
    const current = session.value;
    if (!current) return [];
    const own = skills.chosen[current.id];
    return own ?? (entries.value.length ? [] : (skills.defaults[current.projectId] ?? []));
});
function toggleSkill(path: string) {
    const now = selectedSkills.value;
    skills.chosen[session.value!.id] = now.includes(path)
        ? now.filter((p) => p !== path)
        : [...now, path];
}

/** A one-off: it goes with the next message only. */
const sendFolders = computed(
    () => !!skills.sendFolders[ui.activeSessionId ?? ""] && skills.folders.length > 0,
);

/** Whether a skill asked for at entry `index` was read afterwards. */
function wasRead(index: number, path: string) {
    const later = new Set(entries.value.slice(index).map((e) => e.id));
    return activity.value.some((a) => a.path === path && later.has(a.callId));
}

const folders = ref<SessionFolder[]>([]);
const ownTree = computed(() => folders.value.find((f) => f.role === "project" && f.worktreePath));
async function loadFolders() {
    const id = ui.activeSessionId;
    if (!id) return;
    // An older core has no such call.
    const found = await ipc.sessionFolders(id).catch(() => []);
    if (id === ui.activeSessionId) folders.value = found;
}
watch(
    () => ui.activeSessionId,
    () => {
        folders.value = [];
        void loadFolders();
    },
    { immediate: true },
);
function foldersChanged() {
    void loadFolders();
    void workspace.load(ui.activeSessionId!);
}

const account = useAccountStore();
const logins = useLoginsStore();
const highlighted = ref(0);
const dismissed = ref(false);
/** The command name being typed, or `null` when the menu should stay closed. */
const typed = computed(() => /^\/([\w:-]*)$/.exec(draft.value)?.[1] ?? null);
const commands = computed(() => {
    const needle = typed.value;
    if (needle === null || dismissed.value || !session.value) return [];
    const all =
        account.entry(session.value.agent, session.value.accountId ?? null).report?.commands ?? [];
    const starts = all.filter((c) => c.name.startsWith(needle));
    const contains = all.filter((c) => !c.name.startsWith(needle) && c.name.includes(needle));
    return [...starts, ...contains].slice(0, 8);
});
watch(typed, (value) => {
    highlighted.value = 0;
    if (value === null) dismissed.value = false;
    else if (session.value) void account.load(session.value.agent, session.value.accountId ?? null);
});

// A terminal may be continuing the same conversation.
const visibility = useDocumentVisibility();
useIntervalFn(() => {
    const current = session.value;
    if (!current?.nativeSessionId || busy.value || visibility.value !== "visible") return;
    chat.load(current.id).catch(() => {}); // The next user action reports a lost core.
}, 3000);

/** Both selects can change in one tick, so they are saved together. */
const pending = reactive<{ model?: string; effort?: string; approval?: string }>({});
watch(pending, async () => {
    const current = session.value;
    if (!current || Object.values(pending).every((v) => v === undefined)) return;
    const model = pending.model ?? current.model ?? "";
    const effort = pending.effort ?? current.effort ?? "";
    const approval = pending.approval ?? null;
    delete pending.approval;
    delete pending.model;
    delete pending.effort;
    await attempt(async () => {
        await ipc.configureSession(current.id, model || null, effort || null, approval);
        await sessions.load();
    });
});

const APPROVALS: Record<Approval, string> = {
    ask: "Ask first",
    edits: "Auto edits",
    auto: "Auto",
    all: "Approve all",
};
const approvals = computed(
    () => agents.byId(session.value?.agent ?? "")?.capabilities.approvals ?? [],
);

const renaming = ref(false);
watch(
    () => ui.activeSessionId,
    () => (renaming.value = false),
);

async function rename(title: string) {
    const id = session.value!.id;
    renaming.value = false;
    await attempt(() => sessions.rename(id, title));
}

function complete(name: string) {
    draft.value = `/${name} `;
}
/** Follow the stream only while the reader is at the bottom. */
let pinned = true;

/** Rendering a long conversation is slow, so only a tail of it is on screen. */
const PAGE = 60;
/** First rendered entry; `null` follows the end. */
const from = ref<number | null>(null);
const start = computed(() => from.value ?? Math.max(0, entries.value.length - PAGE));
const visible = computed(() => entries.value.slice(start.value));
const questions = computed(() =>
    entries.value.flatMap((e, index) =>
        e.kind === "message" && e.role === "user"
            ? [{ index, text: splitSkills(e.content).text }]
            : [],
    ),
);

async function showEarlier() {
    const el = scroller.value;
    if (!el || start.value === 0) return;
    const fromBottom = el.scrollHeight - el.scrollTop;
    from.value = Math.max(0, start.value - PAGE);
    await nextTick();
    // Keep the reader where they were.
    el.scrollTop = el.scrollHeight - fromBottom;
}

async function jump(index: number) {
    pinned = false;
    from.value = Math.min(start.value, Math.max(0, index - 2));
    await nextTick();
    const el = scroller.value;
    const target = el?.querySelector(`[data-index="${index}"]`);
    if (!el || !target) return;
    el.scrollTop += target.getBoundingClientRect().top - el.getBoundingClientRect().top - 12;
}

watch(
    () => ui.activeSessionId,
    async (id) => {
        error.value = null;
        confirmingDelete.value = false;
        pinned = true;
        from.value = null;
        tab.value = "chat";
        if (!id) return;
        try {
            await chat.load(id);
        } catch (err) {
            error.value = errorMessage(err);
        }
    },
    { immediate: true },
);

watch(
    [entries, () => requests.value.length],
    async () => {
        if (!pinned) return;
        await nextTick();
        scroller.value?.scrollTo({ top: scroller.value.scrollHeight });
    },
    // Immediate: a transcript already in memory does not change when reopened.
    { deep: true, immediate: true },
);

function onScroll() {
    const el = scroller.value!;
    pinned = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
    // Stop the window sliding under someone who is reading further up.
    if (!pinned) from.value ??= start.value;
    if (el.scrollTop < 80) void showEarlier();
}

async function attempt(action: () => Promise<unknown>) {
    error.value = null;
    try {
        await action();
    } catch (err) {
        error.value = errorMessage(err);
    }
}

const canSteer = computed(
    () => busy.value && agents.byId(session.value?.agent ?? "")?.capabilities.steering === true,
);

/** Clears the composer, and gives the text back if it did not get through. */
async function submit(deliver: (id: string, text: string) => Promise<unknown>) {
    const id = ui.activeSessionId;
    const text = draft.value;
    if (!id || !text.trim()) return;
    const asked = selectedSkills.value;
    const listed = sendFolders.value;
    chat.drafts[id] = "";
    skills.chosen[id] = [];
    skills.sendFolders[id] = false;
    pinned = true;
    from.value = null;
    await attempt(async () => {
        try {
            await deliver(id, withSkills(text, asked, listed ? skills.folders : []));
        } catch (err) {
            chat.drafts[id] = text;
            skills.chosen[id] = asked;
            skills.sendFolders[id] = listed;
            throw err;
        }
        await loadQueue();
    });
}
/** While a turn runs the message waits for it to end. */
const send = () => submit(busy.value ? ipc.queueMessage : sessions.send);
const tellNow = () => submit(ipc.steerMessage);

const queued = ref<{ id: string; content: string }[]>([]);
async function loadQueue() {
    const id = ui.activeSessionId;
    if (!id) return;
    // An older core has no queue.
    const found = await ipc.queuedMessages(id).catch(() => []);
    if (id === ui.activeSessionId) queued.value = found;
}
// The core takes one off as it sends it, which shows up as a new entry and a new state.
watch(
    [() => ui.activeSessionId, () => entries.value.length, () => session.value?.state],
    ([id], before) => {
        if (id !== before?.[0]) queued.value = [];
        void loadQueue();
    },
    { immediate: true },
);

const unqueue = (id: string) =>
    attempt(async () => {
        await ipc.unqueueMessage(ui.activeSessionId!, id);
        await loadQueue();
    });
/** Back into the composer, after whatever is already there. */
async function edit(message: { id: string; content: string }) {
    await unqueue(message.id);
    draft.value = [draft.value, message.content].filter((t) => t.trim()).join("\n");
}

function onKeydown(e: KeyboardEvent) {
    const count = commands.value.length;
    if (count) {
        const current = commands.value[highlighted.value];
        if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            const step = e.key === "ArrowDown" ? 1 : -1;
            highlighted.value = (highlighted.value + step + count) % count;
            return;
        }
        if (e.key === "Escape") return void (dismissed.value = true);
        // Enter on a fully typed command falls through and sends it.
        if (e.key === "Tab" || (e.key === "Enter" && current.name !== typed.value)) {
            e.preventDefault();
            return complete(current.name);
        }
    }
    if (e.key !== "Enter" || e.shiftKey || e.isComposing) return;
    e.preventDefault();
    if ((e.ctrlKey || e.metaKey) && canSteer.value) void tellNow();
    else void send();
}

/** A link must never navigate the app window itself. */
function onLink(e: MouseEvent) {
    const link = (e.target as HTMLElement).closest("a");
    if (!link) return;
    e.preventDefault();
    void attempt(() => openExternal(link.href));
}

const stop = () => attempt(() => ipc.stopSession(session.value!.id));
const remove = () =>
    attempt(async () => {
        await sessions.remove(session.value!.id);
        ui.view = "sessions";
    });
</script>

<template>
    <div v-if="!session" class="text-faint px-6 py-5">Session not found.</div>
    <div v-else class="flex h-full flex-col">
        <header class="border-line flex flex-wrap items-center gap-3 border-b px-6 py-3">
            <div class="min-w-0">
                <TitleInput
                    v-if="renaming"
                    :title="session.title"
                    class="text-[17px] font-semibold"
                    @save="rename"
                    @cancel="renaming = false"
                />
                <h1
                    v-else
                    class="text-ink truncate text-[17px] font-semibold"
                    dir="auto"
                    tabindex="0"
                    title="Double-click to rename"
                    @dblclick="renaming = true"
                    @keydown.enter="renaming = true"
                >
                    {{ session.title }}
                </h1>
                <div class="text-mut flex items-center gap-2 text-[12px]">
                    <span class="size-1.5 rounded-full" :class="agentIdentity(session.agent).dot" />
                    {{ agentIdentity(session.agent).name }}
                    <span
                        v-if="logins.label(session.agent, session.accountId)"
                        class="border-line-2 text-ink rounded-full border px-2"
                    >
                        {{ logins.label(session.agent, session.accountId) }}
                    </span>
                    <span>· {{ session.projectName }}</span>
                    <span
                        v-if="ownTree"
                        class="border-ring text-claude rounded-full border px-2 font-mono"
                        :title="ownTree.worktreePath ?? ''"
                    >
                        worktree · {{ ownTree.branch }}
                    </span>
                </div>
            </div>
            <div class="ml-auto flex flex-wrap items-center justify-end gap-2">
                <UsageBadges
                    :agent="session.agent"
                    :login="session.accountId ?? null"
                    :busy="busy"
                />
                <span
                    v-if="session.approval === 'all'"
                    class="border-warn text-warn rounded-full border px-2.5 py-0.5 text-[12px]"
                    title="Every action this agent asks for is allowed without showing it to you."
                >
                    Approving everything
                </span>
                <StatusPill :state="session.state" />
            </div>
            <Button v-if="busy" variant="outline" size="sm" @click="stop">Stop</Button>
            <Button v-if="confirmingDelete" variant="danger" size="sm" @click="remove">
                Confirm delete
            </Button>
            <Button v-else variant="ghost" size="sm" @click="confirmingDelete = true">
                Delete
            </Button>
        </header>

        <nav class="border-line flex gap-1 border-b px-6 py-1.5" aria-label="Session">
            <Button
                v-for="(label, key) in TABS"
                :key="key"
                :variant="tab === key ? 'outline' : 'ghost'"
                :aria-current="tab === key ? 'page' : undefined"
                size="sm"
                @click="tab = key"
            >
                {{ label }}
                <span v-if="key === 'changes' && changeCount" class="text-faint ml-1">
                    {{ changeCount }}
                </span>
            </Button>
            <div class="ml-auto flex gap-1">
                <Button
                    :variant="panel === 'folders' ? 'outline' : 'ghost'"
                    size="sm"
                    :aria-pressed="panel === 'folders'"
                    @click="togglePanel('folders')"
                >
                    Folders
                    <span v-if="folders.length > 1" class="text-faint ml-1">{{
                        folders.length
                    }}</span>
                </Button>
                <Button
                    :variant="panel === 'files' ? 'outline' : 'ghost'"
                    size="sm"
                    :aria-pressed="panel === 'files'"
                    @click="togglePanel('files')"
                >
                    Files
                </Button>
                <Button
                    :variant="panel === 'skills' ? 'outline' : 'ghost'"
                    size="sm"
                    :aria-pressed="panel === 'skills'"
                    @click="togglePanel('skills')"
                >
                    Skills
                    <span v-if="selectedSkills.length" class="text-claude ml-1">{{
                        selectedSkills.length
                    }}</span>
                </Button>
                <Button
                    v-if="used.length"
                    :variant="panel === 'used' ? 'outline' : 'ghost'"
                    size="sm"
                    :aria-pressed="panel === 'used'"
                    @click="togglePanel('used')"
                >
                    Used skills
                    <span class="text-claude ml-1">{{ used.length }}</span>
                </Button>
            </div>
        </nav>

        <div class="flex min-h-0 flex-1">
            <div class="flex min-w-0 flex-1 flex-col" data-drop-message>
                <ChangesTab
                    v-if="tab === 'changes'"
                    :key="session.id"
                    :session-id="session.id"
                    class="min-h-0 flex-1"
                />
                <DetailsTab
                    v-if="tab === 'details'"
                    :key="session.id"
                    :session="session"
                    :folders="folders"
                    :busy="busy"
                    class="min-h-0 flex-1"
                />
                <HistoryTab
                    v-if="tab === 'history'"
                    :key="session.id"
                    :session-id="session.id"
                    class="min-h-0 flex-1"
                />
                <!-- Hidden, not destroyed, so the reader's place in the chat is kept. -->
                <div v-show="tab === 'chat'" class="flex min-h-0 flex-1 flex-col">
                    <div class="relative min-h-0 flex-1">
                        <div ref="scroller" class="h-full overflow-y-auto" @scroll="onScroll">
                            <div
                                class="mx-auto flex max-w-[780px] flex-col gap-3 px-6 py-5"
                                :class="questions.length > 1 && 'pr-14'"
                            >
                                <Button
                                    v-if="start > 0"
                                    variant="ghost"
                                    size="sm"
                                    @click="showEarlier"
                                >
                                    Show earlier messages
                                </Button>
                                <p v-if="entries.length === 0" class="text-faint">
                                    Send a message to start. The agent asks before actions that need
                                    approval.
                                </p>
                                <template
                                    v-for="(entry, offset) in visible"
                                    :key="`${entry.kind}:${entry.id}`"
                                >
                                    <ToolCard
                                        v-if="entry.kind === 'tool'"
                                        :tool="entry"
                                        :skills="activityByCall.get(entry.id)"
                                    />
                                    <div
                                        v-else-if="entry.role === 'user'"
                                        :data-index="start + offset"
                                        class="bg-ring/15 border-ring rounded-card prose-chat text-ink max-w-[85%] self-end border-s-4 px-3.5 py-2 whitespace-pre-wrap"
                                        :dir="textDirection(splitSkills(entry.content).text)"
                                    >
                                        {{ splitSkills(entry.content).text }}
                                        <span
                                            v-if="
                                                splitSkills(entry.content).paths.length ||
                                                splitSkills(entry.content).directories.length
                                            "
                                            class="mt-1.5 flex flex-wrap gap-1.5"
                                            dir="ltr"
                                        >
                                            <span
                                                v-if="splitSkills(entry.content).directories.length"
                                                class="border-line text-mut rounded-full border px-2 text-[11px]"
                                                :title="
                                                    splitSkills(entry.content).directories.join(
                                                        '\n',
                                                    )
                                                "
                                            >
                                                Skills directory
                                            </span>
                                            <span
                                                v-for="path in splitSkills(entry.content).paths"
                                                :key="path"
                                                class="border-line-2 flex items-center gap-1.5 rounded-full border px-2 text-[11px] whitespace-nowrap"
                                                :title="path"
                                            >
                                                {{ skills.nameOf(path) }}
                                                <span
                                                    v-if="wasRead(start + offset, path)"
                                                    class="text-ok"
                                                    >read</span
                                                >
                                                <span v-else-if="busy" class="text-faint"
                                                    >waiting</span
                                                >
                                                <button
                                                    v-else
                                                    type="button"
                                                    class="text-warn"
                                                    title="Ask for it again with your next message"
                                                    @click="
                                                        selectedSkills.includes(path) ||
                                                        toggleSkill(path)
                                                    "
                                                >
                                                    not read · ask again
                                                </button>
                                            </span>
                                        </span>
                                    </div>
                                    <div v-else>
                                        <div
                                            class="prose-chat"
                                            @click="onLink"
                                            v-html="renderMarkdown(entry.content)"
                                        />
                                        <CopyButton :text="entry.content" class="mt-1" />
                                    </div>
                                </template>
                                <ApprovalCard
                                    v-for="r in requests"
                                    :key="r.requestId"
                                    :request="r"
                                />
                                <p
                                    v-if="session.state === 'running'"
                                    class="text-faint animate-pulse text-[12px]"
                                >
                                    Working…
                                </p>
                                <p
                                    v-if="sessions.failures[session.id]"
                                    role="alert"
                                    class="text-warn"
                                    dir="auto"
                                >
                                    {{ sessions.failures[session.id] }}
                                </p>
                                <p v-if="error" role="alert" class="text-warn">{{ error }}</p>
                            </div>
                        </div>
                        <ChatMinimap
                            v-if="questions.length > 1"
                            :questions="questions"
                            @jump="jump"
                        />
                    </div>

                    <form class="border-line border-t px-6 py-3" @submit.prevent="send">
                        <ul
                            v-if="commands.length"
                            class="bg-panel border-line-2 rounded-card mx-auto mb-2 max-w-[732px] border p-1.5"
                            role="listbox"
                            aria-label="Commands"
                        >
                            <li v-for="(c, i) in commands" :key="c.name">
                                <button
                                    type="button"
                                    role="option"
                                    :aria-selected="i === highlighted"
                                    class="rounded-control flex w-full items-baseline gap-3 px-3 py-1.5 text-left"
                                    :class="i === highlighted && 'bg-panel-2'"
                                    @mouseenter="highlighted = i"
                                    @click="complete(c.name)"
                                >
                                    <span class="text-ink shrink-0 font-mono">/{{ c.name }}</span>
                                    <span class="text-faint truncate text-[12px]">{{
                                        c.description
                                    }}</span>
                                </button>
                            </li>
                        </ul>
                        <ul
                            v-if="queued.length"
                            class="mx-auto mb-2 flex max-w-[732px] flex-col gap-1"
                            aria-label="Queued messages"
                        >
                            <li
                                v-for="message in queued"
                                :key="message.id"
                                class="border-line flex items-center gap-2 rounded-lg border border-dashed px-3 py-1 text-[12px]"
                            >
                                <span class="text-faint shrink-0">
                                    {{ busy ? "Queued" : "Held until your next turn ends" }}
                                </span>
                                <span class="text-body min-w-0 flex-1 truncate" dir="auto">
                                    {{ splitSkills(message.content).text }}
                                </span>
                                <button type="button" class="text-mut" @click="edit(message)">
                                    Edit
                                </button>
                                <button type="button" class="text-mut" @click="unqueue(message.id)">
                                    Remove
                                </button>
                            </li>
                        </ul>
                        <div
                            class="bg-panel-2 border-line rounded-card focus-within:border-ring mx-auto max-w-[732px] border p-2 flex flex-col gap-1"
                        >
                            <div
                                v-if="selectedSkills.length || sendFolders"
                                class="flex flex-wrap gap-1.5 px-1"
                            >
                                <button
                                    v-if="sendFolders"
                                    type="button"
                                    class="border-ring text-claude rounded-full border px-2 text-[11px]"
                                    title="Remove"
                                    @click="skills.sendFolders[session.id] = false"
                                >
                                    Skills directory ×
                                </button>
                                <button
                                    v-for="path in selectedSkills"
                                    :key="path"
                                    type="button"
                                    class="border-ring text-claude rounded-full border px-2 text-[11px]"
                                    :title="`Remove ${path}`"
                                    @click="toggleSkill(path)"
                                >
                                    {{ skills.nameOf(path) }} ×
                                </button>
                            </div>
                            <textarea
                                ref="composer"
                                v-model="draft"
                                rows="2"
                                :dir="textDirection(draft)"
                                aria-label="Message"
                                :placeholder="
                                    resumable
                                        ? 'Send a message to resume…'
                                        : 'Message the agent, or / for commands…'
                                "
                                class="prose-chat text-ink max-h-60 min-h-16 w-full resize-none overflow-y-auto bg-transparent px-2 py-1 outline-none"
                                @keydown="onKeydown"
                            />
                            <div class="flex flex-wrap items-center justify-end gap-2">
                                <select
                                    v-if="approvals.length"
                                    aria-label="Approval mode"
                                    class="bg-panel-2 rounded-lg border py-1 pl-2.5 text-[12px]"
                                    :class="
                                        session.approval === 'all'
                                            ? 'border-warn text-warn'
                                            : 'border-line text-ink'
                                    "
                                    :value="session.approval ?? 'ask'"
                                    @change="
                                        pending.approval = (
                                            $event.target as HTMLSelectElement
                                        ).value
                                    "
                                >
                                    <option v-for="mode in approvals" :key="mode" :value="mode">
                                        {{ APPROVALS[mode] }}
                                    </option>
                                </select>
                                <ModelPicker
                                    compact
                                    :agent="session.agent"
                                    :login="session.accountId ?? null"
                                    :model="session.model ?? ''"
                                    :effort="session.effort ?? ''"
                                    @update:model="(value) => (pending.model = value)"
                                    @update:effort="(value) => (pending.effort = value)"
                                />
                                <Button
                                    v-if="canSteer"
                                    variant="outline"
                                    size="sm"
                                    :disabled="!draft.trim()"
                                    title="The agent reads it after the tool it is running (Ctrl+Enter)"
                                    @click="tellNow"
                                >
                                    Tell now
                                </Button>
                                <Button
                                    type="submit"
                                    size="sm"
                                    :disabled="!draft.trim()"
                                    :title="busy ? 'Send when the agent finishes' : undefined"
                                >
                                    {{ busy ? "Queue" : resumable ? "Resume" : "Send" }}
                                </Button>
                            </div>
                        </div>
                    </form>
                </div>
            </div>
            <FoldersPanel
                v-if="panel === 'folders'"
                :key="session.id"
                :session-id="session.id"
                :folders="folders"
                :can-attach="agents.byId(session.agent)?.capabilities.multiDir === true"
                :busy="busy"
                @changed="foldersChanged"
            />
            <FilesPanel
                v-else-if="panel === 'files'"
                :key="`${session.id}:${folders.length}`"
                :session-id="session.id"
                @insert="insert"
            />
            <SkillsPanel
                v-else-if="panel === 'skills'"
                :key="session.id"
                :project-id="session.projectId"
                :selected="selectedSkills"
                :send-folders="sendFolders"
                @toggle="toggleSkill"
                @toggle-folders="skills.sendFolders[session.id] = !sendFolders"
            />
            <UsedSkillsPanel v-else-if="panel === 'used'" :skills="used" />
        </div>
    </div>
</template>
