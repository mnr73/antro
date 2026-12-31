<script setup lang="ts">
import { computed, ref } from "vue";
import Shield from "~icons/lucide/shield-alert";

import Button from "@/components/ui/Button.vue";
import { textDirection } from "@/lib/direction";
import { revealControls } from "@/lib/format";
import { errorMessage } from "@/lib/ipc";
import { usePermissionsStore } from "@/stores/permissions";
import type { Decision } from "@/types/events";
import type { PendingPermission } from "@/types/models";

const props = defineProps<{ request: PendingPermission; context?: string }>();
const store = usePermissionsStore();
const busy = ref(false);
const error = ref<string | null>(null);

/** Everything that will run, never shortened: the user approves what they can read. */
const detail = computed(() => {
    const input = (props.request.input ?? {}) as Record<string, unknown>;
    const { command, ...rest } = input;
    const parts = typeof command === "string" ? [command] : [];
    // The agent's own wording of a command is already shown above.
    if (typeof command === "string") delete rest.description;
    if (Object.keys(rest).length || !parts.length) parts.push(JSON.stringify(rest, null, 2));
    return revealControls(parts.join("\n"));
});

/** The agent's own explanation, unless it only repeats what is shown below. */
const explanation = computed(() => {
    const input = (props.request.input ?? {}) as Record<string, unknown>;
    const text = [input.description, props.request.description].find(
        (d): d is string => typeof d === "string" && d !== "" && d !== input.command,
    );
    return text ? revealControls(text) : null;
});

async function decide(decision: Decision) {
    busy.value = true;
    error.value = null;
    try {
        await store.respond(props.request, decision);
    } catch (err) {
        error.value = errorMessage(err);
        busy.value = false;
    }
}
</script>

<template>
    <section class="border-warn/40 bg-warn/8 rounded-card border p-3.5" aria-live="polite">
        <div class="text-warn flex items-center gap-2 font-semibold">
            <Shield class="size-4 shrink-0" />
            <span class="whitespace-nowrap">Permission request</span>
            <span v-if="context" class="text-mut ml-auto truncate font-normal" dir="auto">
                {{ context }}
            </span>
        </div>
        <p class="text-ink mt-2 font-mono text-[12px]">{{ request.tool }}</p>
        <p v-if="explanation" class="text-ink mt-1" :dir="textDirection(explanation)">
            {{ explanation }}
        </p>
        <p v-if="explanation" class="text-faint text-[12px]">
            The agent’s own description. Check it against what will run.
        </p>
        <pre
            class="bg-code rounded-control mt-2 max-h-60 overflow-auto px-3 py-2 font-mono text-[12px] break-all whitespace-pre-wrap"
            dir="ltr"
            >{{ detail }}</pre>
        <div class="mt-3 flex flex-wrap items-center gap-2">
            <Button size="sm" :disabled="busy" @click="decide('allow')">Approve</Button>
            <Button
                v-if="request.sessionScope"
                variant="outline"
                size="sm"
                :disabled="busy"
                @click="decide('allow_session')"
            >
                Approve for session
            </Button>
            <Button
                variant="danger"
                size="sm"
                class="ml-auto"
                :disabled="busy"
                @click="decide('reject')"
            >
                Reject
            </Button>
        </div>
        <p v-if="request.sessionScope" class="text-faint mt-2 text-[12px]">
            For session allows
            <span class="font-mono break-all" dir="ltr">{{
                revealControls(request.sessionScope)
            }}</span>
            until the agent is stopped.
        </p>
        <p v-if="error" role="alert" class="text-warn mt-2">{{ error }}</p>
    </section>
</template>
