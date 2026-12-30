<script setup lang="ts">
import SessionTable from "@/components/SessionTable.vue";
import TerminalSessions from "@/components/TerminalSessions.vue";
</script>

<template>
    <div class="h-full overflow-y-auto px-6 py-5">
        <h1 class="text-ink mb-3 text-[20px] font-semibold">Sessions</h1>
        <SessionTable />
        <TerminalSessions />
    </div>
</template>
