<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";

import CopyButton from "@/components/CopyButton.vue";
import Button from "@/components/ui/Button.vue";
import { errorMessage, ipc } from "@/lib/ipc";
import { useLoginsStore } from "@/stores/logins";

/** The account being looked at; `null` is the CLI's own sign-in. */
const selected = defineModel<string | null>({ required: true });
const props = defineProps<{ agent: string }>();
const store = useLoginsStore();
const logins = computed(() => store.forAgent(props.agent));
const current = computed(() => logins.value.find((l) => l.id === selected.value));
const command = computed(() => {
    const dir = current.value?.configDir.replaceAll("'", "'\\''");
    return `CLAUDE_CONFIG_DIR='${dir}' claude auth login`;
});

const adding = ref(false);
const form = reactive({ name: "", folder: "" });
const error = ref<string | null>(null);
const signedIn = ref<boolean | null>(null);
const checking = ref(false);
const confirming = ref(false);

watch(
    () => form.name,
    (name) => {
        const slug = name.trim().toLowerCase().replace(/\s+/g, "-");
        form.folder = `~/.claude-${slug.replace(/[^\p{L}\p{N}-]/gu, "")}`;
    },
);

async function check() {
    const id = selected.value;
    signedIn.value = null;
    if (!id) return;
    checking.value = true;
    const answer = await ipc.accountSignedIn(id).catch(() => null);
    if (selected.value !== id) return;
    signedIn.value = answer;
    checking.value = false;
}
watch(
    selected,
    () => {
        confirming.value = false;
        error.value = null;
        void check();
    },
    { immediate: true },
);

async function add() {
    error.value = null;
    try {
        const login = await ipc.addAccount(props.agent, form.name, form.folder);
        await store.load();
        adding.value = false;
        form.name = "";
        selected.value = login.id;
    } catch (err) {
        error.value = errorMessage(err);
    }
}

async function remove() {
    if (!confirming.value) return (confirming.value = true);
    error.value = null;
    try {
        await ipc.removeAccount(selected.value!);
        selected.value = null;
        await store.load();
    } catch (err) {
        error.value = errorMessage(err);
    }
}

const field = "border-line bg-panel-2 text-ink rounded-lg border px-3 py-1.5 text-[12px]";
</script>

<template>
    <section class="border-line flex flex-col gap-3 border-b pb-4">
        <div class="flex flex-wrap items-center gap-2" role="group" aria-label="Account">
            <Button
                v-for="login in [{ id: null, name: 'Default account' }, ...logins]"
                :key="login.id ?? 'default'"
                :variant="selected === login.id ? 'outline' : 'ghost'"
                :aria-pressed="selected === login.id"
                size="sm"
                @click="selected = login.id"
            >
                {{ login.name }}
            </Button>
            <Button class="ml-auto" variant="ghost" size="sm" @click="adding = !adding">
                Add account
            </Button>
        </div>

        <form v-if="adding" class="flex flex-wrap items-end gap-2" @submit.prevent="add">
            <label class="text-mut flex flex-col gap-1 text-[12px]">
                Name
                <input v-model="form.name" required placeholder="Work" :class="field" />
            </label>
            <label class="text-mut flex min-w-0 flex-1 flex-col gap-1 text-[12px]">
                Config folder
                <input v-model="form.folder" required :class="[field, 'font-mono']" />
            </label>
            <Button type="submit" size="sm">Add</Button>
        </form>

        <div v-if="current" class="text-mut text-[12px]">
            <p>
                <span v-if="signedIn === true" class="text-ok">Signed in.</span>
                <span v-else-if="signedIn === false" class="text-warn">
                    Not signed in. Run this in a terminal, then check again:
                </span>
                <span v-else-if="checking">Checking the sign-in…</span>
                <span v-else class="text-warn">Could not check the sign-in.</span>
            </p>
            <p
                v-if="signedIn === false"
                class="bg-code text-ink mt-1 rounded-md px-3 py-2 font-mono break-all"
                dir="ltr"
            >
                {{ command }}
            </p>
            <div class="mt-1 flex flex-wrap items-center gap-2">
                <CopyButton :text="command" label="Copy sign-in command" />
                <Button variant="ghost" size="sm" @click="check">Check again</Button>
                <Button class="ml-auto" variant="ghost" size="sm" @click="remove">
                    {{ confirming ? "Click again to remove" : "Remove account" }}
                </Button>
            </div>
        </div>
        <p v-if="error" role="alert" class="text-warn text-[12px]">{{ error }}</p>
    </section>
</template>
