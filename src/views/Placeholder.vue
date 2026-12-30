<script setup lang="ts">
defineProps<{ title: string; note: string }>();
</script>

<template>
    <div class="px-6 py-5">
        <h1 class="text-ink text-[20px] font-semibold">{{ title }}</h1>
        <p class="text-faint mt-2">{{ note }}</p>
    </div>
</template>
