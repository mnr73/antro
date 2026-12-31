<script setup lang="ts">
import { computed, watch } from "vue";

import { useAccountStore } from "@/stores/account";
import { useAgentsStore } from "@/stores/agents";

/** `""` means the agent decides. */
const model = defineModel<string>("model", { required: true });
const effort = defineModel<string>("effort", { required: true });
const props = defineProps<{
    agent: string;
    login?: string | null;
    disabled?: boolean;
    compact?: boolean;
}>();

const account = useAccountStore();
const agents = useAgentsStore();
const capabilities = computed(() => agents.byId(props.agent)?.capabilities);
const known = computed(() => account.entry(props.agent, props.login ?? null).report?.models ?? []);
/** The agent's own "default" entry is already the empty choice. */
const models = computed(() => {
    const list = known.value.filter((m) => m.id !== "default");
    const current = model.value;
    // Keep a choice made elsewhere (a project preference, an older CLI) selectable.
    if (current && !list.some((m) => m.id === current)) {
        list.unshift({ id: current, name: current, description: "" });
    }
    return list;
});
const efforts = computed(() => {
    const chosen = known.value.find((m) => m.id === (model.value || "default"));
    const levels = chosen?.efforts ?? [];
    return effort.value && !levels.includes(effort.value) ? [effort.value, ...levels] : levels;
});

watch(
    () => [props.agent, props.login, capabilities.value],
    () => {
        if (capabilities.value?.account) void account.load(props.agent, props.login ?? null);
    },
    { immediate: true },
);

function pickModel(event: Event) {
    const value = (event.target as HTMLSelectElement).value;
    const levels = known.value.find((m) => m.id === (value || "default"))?.efforts;
    // Not every model has every level.
    if (effort.value && levels && !levels.includes(effort.value)) effort.value = "";
    model.value = value;
}

const field = computed(() =>
    props.compact
        ? "border-line bg-panel-2 text-ink rounded-lg border py-1 pl-2.5 text-[12px] disabled:opacity-60"
        : "rounded-control border-line bg-panel-2 text-ink w-full border px-3 py-2 focus:border-ring",
);
</script>

<template>
    <div
        v-if="capabilities?.modelSelection"
        :class="compact ? 'flex gap-2' : 'flex flex-col gap-4'"
    >
        <label :class="compact ? '' : 'text-mut flex flex-col gap-1.5'">
            <span :class="compact ? 'sr-only' : ''">Model</span>
            <select :value="model" :class="field" :disabled="disabled" @change="pickModel">
                <option value="">Default model</option>
                <option v-for="m in models" :key="m.id" :value="m.id">{{ m.name }}</option>
            </select>
        </label>
        <label v-if="efforts.length" :class="compact ? '' : 'text-mut flex flex-col gap-1.5'">
            <span :class="compact ? 'sr-only' : ''">Thinking effort</span>
            <select v-model="effort" :class="field" :disabled="disabled">
                <option value="">{{ compact ? "Effort: auto" : "Auto" }}</option>
                <option v-for="level in efforts" :key="level" :value="level">
                    {{ compact ? `Effort: ${level}` : level }}
                </option>
            </select>
        </label>
    </div>
</template>
