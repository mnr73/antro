<script setup lang="ts">
import { computed } from "vue";

import ApprovalCard from "@/components/ApprovalCard.vue";
import ProjectList from "@/components/ProjectList.vue";
import SessionTable from "@/components/SessionTable.vue";
import { usePermissionsStore } from "@/stores/permissions";
import { useProjectsStore } from "@/stores/projects";
import { useSessionsStore } from "@/stores/sessions";

const projects = useProjectsStore();
const permissions = usePermissionsStore();
const sessions = useSessionsStore();

const titleOf = (id: string) => sessions.sessions.find((s) => s.id === id)?.title;

const stats = computed(() => [
    { label: "Projects", value: projects.projects.length },
    { label: "Sessions", value: sessions.sessions.length },
    { label: "Running", value: sessions.running },
    {
        label: "Waiting for approval",
        value: sessions.waitingApproval.length,
        warn: sessions.waitingApproval.length > 0,
    },
]);
</script>

<template>
    <div class="flex h-full flex-col">
        <div class="border-line border-b px-6 py-5">
            <h1 class="text-ink text-[20px] font-semibold">Overview</h1>
            <dl class="mt-4 grid grid-cols-4">
                <div v-for="stat in stats" :key="stat.label" class="border-line border-l pl-5">
                    <dt class="text-mut text-[12px]">{{ stat.label }}</dt>
                    <dd
                        class="text-[26px] font-semibold tabular-nums"
                        :class="stat.warn ? 'text-warn' : 'text-ink'"
                    >
                        {{ stat.value }}
                    </dd>
                </div>
            </dl>
        </div>
        <div class="grid min-h-0 flex-1 grid-cols-[1fr_340px]">
            <section class="overflow-y-auto px-6 py-4">
                <h2 class="text-ink mb-2 font-semibold">Sessions</h2>
                <p v-if="sessions.error" role="alert" class="text-warn">{{ sessions.error }}</p>
                <SessionTable v-else />
            </section>
            <aside class="border-line overflow-y-auto border-l px-5 py-4">
                <div v-if="permissions.pending.length" class="mb-5 flex flex-col gap-3">
                    <h2 class="text-ink font-semibold">Needs you</h2>
                    <ApprovalCard
                        v-for="r in permissions.pending"
                        :key="`${r.sessionId}:${r.requestId}`"
                        :request="r"
                        :context="titleOf(r.sessionId)"
                    />
                </div>
                <h2 class="text-ink mb-2 font-semibold">Projects</h2>
                <ProjectList />
            </aside>
        </div>
    </div>
</template>
