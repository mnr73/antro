<script setup lang="ts">
import { computed, reactive, ref, useTemplateRef, watch } from "vue";

import FolderPicker from "@/components/FolderPicker.vue";
import ModelPicker from "@/components/ModelPicker.vue";
import WorktreeSetup from "@/components/WorktreeSetup.vue";
import Button from "@/components/ui/Button.vue";
import { errorMessage, ipc } from "@/lib/ipc";
import { loadSetup, saveSetup } from "@/lib/worktreeSetup";
import { useAgentsStore } from "@/stores/agents";
import { useLoginsStore } from "@/stores/logins";
import { useProjectsStore } from "@/stores/projects";
import { useSessionsStore } from "@/stores/sessions";
import { useUiStore } from "@/stores/ui";
import type { LinkedFolder } from "@/types/models";

const ui = useUiStore();
const projects = useProjectsStore();
const agents = useAgentsStore();
const sessions = useSessionsStore();
const logins = useLoginsStore();
const dialog = useTemplateRef("dialog");

const form = reactive({
    projectId: "",
    agent: "",
    title: "",
    model: "",
    effort: "",
    accountId: "",
});
const error = ref<string | null>(null);
const busy = ref(false);

const agent = computed(() => agents.byId(form.agent));
const accounts = computed(() => logins.forAgent(form.agent));
/** A project default belonging to another agent does not apply. */
const login = computed(() => accounts.value.find((l) => l.id === form.accountId)?.id ?? null);
const usable = computed(() => agent.value?.detection.supported === true);
const multiDir = computed(() => agent.value?.capabilities.multiDir === true);

const projectPath = computed(() => projects.projects.find((p) => p.id === form.projectId)?.path);
const isRepo = ref(false);
const isolate = ref(false);
const setup = reactive({ copy: ".env*", run: "" });
const linked = ref<LinkedFolder[]>([]);

watch(
    () => [ui.newSessionFor === null, projectPath.value] as const,
    async ([closed, path]) => {
        isRepo.value = false;
        isolate.value = false;
        linked.value = [];
        if (closed || !path) return;
        const info = await ipc.inspectPath(path).catch(() => null);
        const saved = await loadSetup(path);
        if (path !== projectPath.value) return;
        isRepo.value = !!info?.git;
        Object.assign(setup, saved);
    },
);

watch(
    () => ui.newSessionFor,
    async (projectId) => {
        if (projectId === null) return dialog.value?.close();
        const project = projects.projects.find((p) => p.id === projectId) ?? projects.projects[0];
        Object.assign(form, { projectId: project?.id ?? "", agent: "", title: "" });
        Object.assign(form, { model: "", effort: "", accountId: project?.accountId ?? "" });
        await logins.load();
        error.value = null;
        dialog.value?.showModal();
        await agents.load();
        const preferred = agents.byId(project?.preferredAgent ?? "");
        form.agent = preferred?.id ?? agents.agents[0]?.id ?? "";
        if (preferred) form.model = project?.preferredModel ?? "";
    },
);

watch(
    () => form.projectId,
    (id) => (form.accountId = projects.projects.find((p) => p.id === id)?.accountId ?? ""),
);

async function submit() {
    busy.value = true;
    error.value = null;
    try {
        if (isolate.value) await saveSetup(projectPath.value!, setup);
        const session = await sessions.create({
            projectId: form.projectId,
            agent: form.agent,
            title: form.title,
            model: form.model || null,
            effort: form.effort || null,
            accountId: login.value,
            worktree: isolate.value ? { ...setup } : null,
            linked: multiDir.value ? linked.value : [],
        });
        ui.newSessionFor = null;
        ui.openSession(session.id);
    } catch (err) {
        error.value = errorMessage(err);
    } finally {
        busy.value = false;
    }
}

const field =
    "rounded-control border-line bg-panel-2 text-ink w-full border px-3 py-2 outline-none focus:border-ring";
</script>

<template>
    <dialog
        ref="dialog"
        class="border-line-2 bg-panel w-[500px] rounded-[14px] border p-0"
        @close="ui.newSessionFor = null"
    >
        <form class="flex max-h-[85vh] flex-col gap-4 overflow-y-auto p-6" @submit.prevent="submit">
            <h2 class="text-ink text-[17px] font-semibold">New session</h2>
            <p v-if="projects.projects.length === 0" class="text-mut">Create a project first.</p>
            <label class="text-mut flex flex-col gap-1.5">
                Project
                <select v-model="form.projectId" required :class="field">
                    <option v-for="p in projects.projects" :key="p.id" :value="p.id">
                        {{ p.name }}
                    </option>
                </select>
            </label>
            <label class="text-mut flex flex-col gap-1.5">
                Agent
                <select v-model="form.agent" required :class="field">
                    <option v-for="a in agents.agents" :key="a.id" :value="a.id">
                        {{ a.displayName }} {{ a.detection.version ?? "(not installed)" }}
                    </option>
                </select>
            </label>
            <label v-if="accounts.length" class="text-mut flex flex-col gap-1.5">
                Account
                <select
                    :value="login ?? ''"
                    :class="field"
                    @change="form.accountId = ($event.target as HTMLSelectElement).value"
                >
                    <option value="">Default account</option>
                    <option v-for="l in accounts" :key="l.id" :value="l.id">{{ l.name }}</option>
                </select>
            </label>
            <p v-if="agent && !agent.detection.installed" class="text-warn">
                {{ agent.displayName }} was not found on this machine.
            </p>
            <p v-else-if="agent && !agent.detection.supported" class="text-warn">
                This version is older than the one Antro was tested with. Update the CLI.
            </p>
            <p v-else-if="agent?.detection.signedIn === false" class="text-warn">
                Not signed in. Run its official login in a terminal first.
            </p>
            <label class="text-mut flex flex-col gap-1.5">
                Title
                <input v-model="form.title" dir="auto" placeholder="New session" :class="field" />
            </label>
            <ModelPicker
                v-if="form.agent"
                v-model:model="form.model"
                v-model:effort="form.effort"
                :agent="form.agent"
                :login="login"
            />
            <div v-if="isRepo" class="flex flex-col gap-2">
                <label class="text-mut flex items-center gap-2">
                    <input v-model="isolate" type="checkbox" class="accent-ring" />
                    Work in a separate worktree
                </label>
                <p class="text-faint text-[12px]">
                    Its own copy on a new branch, so sessions do not edit the same files. It starts
                    from the last commit; uncommitted changes stay where they are.
                </p>
                <WorktreeSetup v-if="isolate" :model-value="setup" />
            </div>
            <details v-if="multiDir">
                <summary class="text-mut cursor-pointer">
                    Other folders<span v-if="linked.length"> ({{ linked.length }})</span>
                </summary>
                <div class="mt-2 flex flex-col gap-2">
                    <div
                        v-for="(folder, i) in linked"
                        :key="folder.path"
                        class="text-ink flex items-center gap-2 font-mono text-[12px]"
                    >
                        <span class="min-w-0 flex-1 truncate" dir="ltr">{{ folder.path }}</span>
                        <span v-if="folder.worktree" class="text-claude">worktree</span>
                        <Button variant="ghost" size="sm" @click="linked.splice(i, 1)"
                            >Remove</Button
                        >
                    </div>
                    <FolderPicker label="Add folder" @add="linked.push($event)" />
                </div>
            </details>
            <p class="text-faint text-[12px]">
                The agent loads this folder's own settings and hooks. Only use folders you trust.
            </p>
            <p v-if="error || agents.error" role="alert" class="text-warn">
                {{ error ?? agents.error }}
            </p>
            <div class="border-line flex justify-end gap-2 border-t pt-4">
                <Button variant="ghost" @click="ui.newSessionFor = null">Cancel</Button>
                <Button type="submit" :disabled="busy || !usable || !form.projectId">
                    Start session
                </Button>
            </div>
        </form>
    </dialog>
</template>
