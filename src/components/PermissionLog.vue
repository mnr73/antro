<script setup lang="ts">
import { onMounted, ref } from "vue";

import { revealControls } from "@/lib/format";
import { errorMessage, ipc } from "@/lib/ipc";
import type { PermissionRecord } from "@/types/models";

const records = ref<PermissionRecord[]>([]);
const error = ref<string | null>(null);

const LABELS: Record<string, string> = {
    allow: "Approved",
    allow_session: "Approved for session",
    allow_auto: "Approved automatically",
    reject: "Rejected",
    cancelled: "Cancelled",
};

onMounted(async () => {
    try {
        records.value = await ipc.permissionLog();
    } catch (err) {
        error.value = errorMessage(err);
    }
});
</script>

<template>
    <p v-if="error" role="alert" class="text-warn">{{ error }}</p>
    <p v-else-if="records.length === 0" class="text-faint">No permission requests yet.</p>
    <table v-else class="w-full table-fixed text-left text-[12px]">
        <tbody>
            <tr
                v-for="r in records"
                :key="`${r.sessionId}:${r.requestId}`"
                class="border-line border-b align-top"
            >
                <td class="text-faint w-44 py-1.5 font-mono">
                    {{ new Date(r.requestedAt).toLocaleString("en-GB") }}
                </td>
                <td class="w-40">{{ r.decision ? LABELS[r.decision] : "Waiting" }}</td>
                <td class="w-20">{{ r.tool }}</td>
                <td class="text-mut font-mono break-all" dir="ltr">
                    {{ revealControls(r.input) }}
                </td>
            </tr>
        </tbody>
    </table>
</template>
