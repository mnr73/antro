<script setup lang="ts">
import { reactive, ref } from "vue";

import CopyButton from "@/components/CopyButton.vue";
import Button from "@/components/ui/Button.vue";
import { errorMessage } from "@/lib/ipc";
import { useMachinesStore } from "@/stores/machines";

const store = useMachinesStore();
const form = reactive({ name: "", destination: "" });
const error = ref<string | null>(null);
const field = "border-line bg-panel-2 text-ink rounded-lg border px-3 py-1.5 text-[12px]";

function add() {
    error.value = null;
    try {
        store.add(form);
        Object.assign(form, { name: "", destination: "" });
    } catch (err) {
        error.value = errorMessage(err);
    }
}
</script>

<template>
    <div class="h-full overflow-y-auto px-6 py-5">
        <div class="max-w-[760px]">
            <h1 class="text-ink text-[20px] font-semibold">Machines</h1>
            <p class="text-mut mt-1 mb-4">
                Agents on a server keep working when this window is closed.
            </p>
            <p v-if="store.error" role="alert" class="text-warn mb-3 whitespace-pre-wrap">
                {{ store.error }}
            </p>

            <ul class="border-line rounded-card border">
                <li
                    v-for="m in [{ name: 'This computer', destination: '' }, ...store.machines]"
                    :key="m.destination"
                    class="border-line flex items-center gap-3 border-b px-4 py-3 last:border-b-0"
                >
                    <span
                        class="size-2 rounded-full"
                        :class="store.active === m.destination ? 'bg-ok' : 'bg-line-2'"
                    />
                    <span class="text-ink font-semibold">{{ m.name }}</span>
                    <span class="text-faint min-w-0 flex-1 truncate font-mono text-[12px]">
                        {{ m.destination }}
                    </span>
                    <span v-if="store.active === m.destination" class="text-ok text-[12px]">
                        In use
                    </span>
                    <Button
                        v-else
                        variant="outline"
                        size="sm"
                        :disabled="store.connecting !== null"
                        @click="store.use(m.destination)"
                    >
                        {{ store.connecting === m.destination ? "Connecting…" : "Connect" }}
                    </Button>
                    <Button
                        v-if="m.destination && store.active !== m.destination"
                        variant="ghost"
                        size="sm"
                        @click="store.remove(m.destination)"
                    >
                        Remove
                    </Button>
                </li>
            </ul>

            <h2 class="text-ink mt-6 mb-2 font-semibold">Add a server</h2>
            <form class="flex flex-wrap items-end gap-2" @submit.prevent="add">
                <label class="text-mut flex flex-col gap-1 text-[12px]">
                    Name
                    <input v-model="form.name" placeholder="My server" :class="field" />
                </label>
                <label class="text-mut flex min-w-0 flex-1 flex-col gap-1 text-[12px]">
                    SSH destination
                    <input
                        v-model="form.destination"
                        required
                        placeholder="user@host"
                        dir="ltr"
                        :class="[field, 'font-mono']"
                    />
                </label>
                <Button type="submit" size="sm">Add</Button>
            </form>
            <p v-if="error" role="alert" class="text-warn mt-2">{{ error }}</p>

            <h2 class="text-ink mt-6 mb-2 font-semibold">Setting a server up</h2>
            <ol class="text-mut list-decimal space-y-2 pl-5 text-[12px]">
                <li>
                    Make sure <code class="font-mono">ssh user@host</code> works from a terminal
                    with a key, without asking for a password.
                </li>
                <li>
                    In the Antro source folder, run the installer (needs Docker on this computer):
                    <div class="bg-code text-ink mt-1 rounded-md px-3 py-2 font-mono" dir="ltr">
                        scripts/server/install.sh user@host
                    </div>
                    <CopyButton text="scripts/server/install.sh user@host" label="Copy command" />
                </li>
                <li>
                    Install the agents on the server and sign in there, for example
                    <code class="font-mono">claude auth login</code>.
                </li>
            </ol>
        </div>
    </div>
</template>
