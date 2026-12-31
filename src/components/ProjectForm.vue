<script setup lang="ts">
import { computed, reactive, ref, useTemplateRef, watch } from "vue";

import Button from "@/components/ui/Button.vue";
import { AGENT_IDS, agentIdentity } from "@/lib/agents";
import { folderName } from "@/lib/format";
import { errorMessage, ipc, pickFolder } from "@/lib/ipc";
import { useLoginsStore } from "@/stores/logins";
import { useProjectsStore } from "@/stores/projects";
import { useSessionsStore } from "@/stores/sessions";
import { useUiStore } from "@/stores/ui";
import type { PathInfo, ProjectInput } from "@/types/models";

const ui = useUiStore();
const store = useProjectsStore();
const logins = useLoginsStore();
const dialog = useTemplateRef("dialog");

const empty: ProjectInput = {
    name: "",
    description: "",
    path: "",
    preferredAgent: null,
    preferredModel: null,
    accountId: null,
    instructions: "",
};
const form = reactive<ProjectInput>({ ...empty });
const info = ref<PathInfo | null>(null);
const error = ref<string | null>(null);
const busy = ref(false);
const confirmingDelete = ref(false);

const editing = computed(() => (typeof ui.projectForm === "object" ? ui.projectForm : null));

watch(
    () => ui.projectForm,
    (value) => {
        if (value === null) return dialog.value?.close();
        const source = value === "new" ? empty : value;
        Object.assign(form, {
            name: source.name,
            description: source.description,
            path: source.path,
            preferredAgent: source.preferredAgent,
            preferredModel: source.preferredModel,
            accountId: source.accountId ?? null,
            instructions: source.instructions,
        });
        info.value = null;
        error.value = null;
        confirmingDelete.value = false;
        dialog.value?.showModal();
        void logins.load();
        void inspect();
    },
);

async function inspect() {
    const path = form.path.trim();
    if (!path) return (info.value = null);
    try {
        const result = await ipc.inspectPath(path);
        // The field may have changed while the core was looking.
        if (path === form.path.trim()) info.value = result;
    } catch (err) {
        error.value = errorMessage(err);
    }
}

async function browse() {
    const path = await pickFolder();
    if (!path) return;
    form.path = path;
    form.name ||= folderName(path);
    await inspect();
}

async function run(action: () => Promise<unknown>) {
    busy.value = true;
    error.value = null;
    try {
        await action();
        ui.projectForm = null;
    } catch (err) {
        error.value = errorMessage(err);
    } finally {
        busy.value = false;
    }
}

const submit = () => run(() => store.save({ ...form }, editing.value?.id));
const remove = () =>
    run(async () => {
        await store.remove(editing.value!.id);
        await useSessionsStore().load();
    });

const field =
    "rounded-control border-line bg-panel-2 text-ink w-full border px-3 py-2 outline-none focus:border-ring";
</script>

<template>
    <dialog
        ref="dialog"
        class="border-line-2 bg-panel w-[560px] rounded-[14px] border p-0"
        @close="ui.projectForm = null"
    >
        <form class="flex flex-col gap-4 p-6" @submit.prevent="submit">
            <h2 class="text-ink text-[17px] font-semibold">
                {{ editing ? "Edit project" : "New project" }}
            </h2>

            <div class="flex flex-col gap-1.5">
                <label for="project-path" class="text-mut">Folder</label>
                <div class="flex gap-2">
                    <input
                        id="project-path"
                        v-model="form.path"
                        required
                        placeholder="/home/you/code/app"
                        :class="[field, 'font-mono text-[12px]']"
                        @change="inspect"
                    />
                    <Button variant="outline" @click="browse">Browse…</Button>
                </div>
                <p v-if="info && !info.exists" class="text-warn text-[12px]">Folder not found.</p>
                <p v-else-if="info" class="text-faint font-mono text-[12px]">
                    <template v-if="info.git">
                        git · {{ info.git.branch ?? "detached HEAD" }} ·
                        {{ info.git.dirtyFiles }} changed
                    </template>
                    <template v-else>not a git repository</template>
                    <template v-if="info.instructionFiles.length">
                        · found {{ info.instructionFiles.join(", ") }}
                    </template>
                </p>
            </div>

            <label class="text-mut flex flex-col gap-1.5">
                Name
                <input v-model="form.name" required :class="field" />
            </label>
            <label class="text-mut flex flex-col gap-1.5">
                Description
                <input v-model="form.description" :class="field" />
            </label>
            <div class="flex gap-3">
                <label class="text-mut flex flex-1 flex-col gap-1.5">
                    Preferred agent
                    <select v-model="form.preferredAgent" :class="field">
                        <option :value="null">None</option>
                        <option v-for="id in AGENT_IDS" :key="id" :value="id">
                            {{ agentIdentity(id).name }}
                        </option>
                    </select>
                </label>
                <label class="text-mut flex flex-1 flex-col gap-1.5">
                    Preferred model
                    <input v-model="form.preferredModel" :class="field" />
                </label>
            </div>
            <label v-if="logins.logins.length" class="text-mut flex flex-col gap-1.5">
                Account for this project
                <select v-model="form.accountId" :class="field">
                    <option :value="null">Default account</option>
                    <option v-for="l in logins.logins" :key="l.id" :value="l.id">
                        {{ l.name }} ({{ agentIdentity(l.agent).name }})
                    </option>
                </select>
            </label>
            <label class="text-mut flex flex-col gap-1.5">
                Project instructions
                <textarea v-model="form.instructions" rows="3" dir="auto" :class="field" />
            </label>

            <p v-if="error" role="alert" class="text-warn">{{ error }}</p>

            <div class="border-line flex items-center gap-2 border-t pt-4">
                <template v-if="editing">
                    <template v-if="confirmingDelete">
                        <span class="text-mut">Sessions are removed, files are kept.</span>
                        <Button variant="danger" :disabled="busy" @click="remove">
                            Confirm delete
                        </Button>
                    </template>
                    <Button v-else variant="danger" @click="confirmingDelete = true">Delete</Button>
                </template>
                <Button class="ml-auto" variant="ghost" @click="ui.projectForm = null">
                    Cancel
                </Button>
                <Button type="submit" :disabled="busy">
                    {{ editing ? "Save" : "Create project" }}
                </Button>
            </div>
        </form>
    </dialog>
</template>
