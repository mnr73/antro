<script setup lang="ts">
import { useProjectsStore } from "@/stores/projects";
import { useUiStore } from "@/stores/ui";

const store = useProjectsStore();
const ui = useUiStore();
</script>

<template>
    <p v-if="store.error" role="alert" class="text-warn py-3">{{ store.error }}</p>
    <p v-else-if="store.projects.length === 0 && !store.loading" class="text-faint py-3">
        No projects yet. Create one from a local folder.
    </p>
    <ul v-else>
        <li v-for="project in store.projects" :key="project.id" class="border-line border-b">
            <button
                type="button"
                class="hover:bg-panel-2 w-full py-2.5 text-left"
                @click="ui.projectForm = project"
            >
                <div class="text-ink font-medium">{{ project.name }}</div>
                <div v-if="project.description" class="text-mut text-[12px]">
                    {{ project.description }}
                </div>
                <div class="text-faint truncate font-mono text-[11px]" dir="ltr">
                    {{ project.path }}
                </div>
            </button>
        </li>
    </ul>
</template>
