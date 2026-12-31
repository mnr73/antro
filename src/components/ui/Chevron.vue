<script setup lang="ts">
defineProps<{ open: boolean }>();
</script>

<template>
    <svg
        viewBox="0 0 16 16"
        class="text-faint size-3 shrink-0"
        :class="open && 'rotate-90'"
        fill="none"
        stroke="currentColor"
        stroke-width="1.8"
        aria-hidden="true"
    >
        <path d="m6 4 4 4-4 4" />
    </svg>
</template>
