<script setup lang="ts">
import Button from "@/components/ui/Button.vue";
import { useProjectsStore } from "@/stores/projects";
import { useUiStore } from "@/stores/ui";

const store = useProjectsStore();
const ui = useUiStore();
</script>

<template>
    <p v-if="store.error" role="alert" class="text-warn py-3">{{ store.error }}</p>
    <div
        v-else-if="store.projects.length === 0 && !store.loading"
        class="flex flex-col items-start gap-3 py-3"
    >
        <p class="text-mut">No projects yet. Add a local folder to work on.</p>
        <Button variant="outline" size="sm" @click="ui.projectForm = 'new'">New project</Button>
    </div>
    <ul v-else>
        <li v-for="project in store.projects" :key="project.id" class="border-line border-b">
            <button
                type="button"
                class="hover:bg-panel-2 rounded-control w-full px-3 py-2.5 text-left"
                @click="ui.projectForm = project"
            >
                <div class="text-ink font-medium">{{ project.name }}</div>
                <div v-if="project.description" class="text-mut text-[12px]">
                    {{ project.description }}
                </div>
                <div class="text-faint truncate font-mono text-[12px]" dir="ltr">
                    {{ project.path }}
                </div>
            </button>
        </li>
    </ul>
</template>
