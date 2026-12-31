<script setup lang="ts">
import { computed, ref } from "vue";

import { searchSkills } from "@/lib/skills";
import { useSkillsStore } from "@/stores/skills";
import { useUiStore } from "@/stores/ui";

const props = defineProps<{
    projectId: string;
    selected: string[];
    /** The next message lists the skill folders. */
    sendFolders: boolean;
}>();
const emit = defineEmits<{ toggle: [path: string]; toggleFolders: [] }>();

const store = useSkillsStore();
const ui = useUiStore();
const query = ref("");
// Skills may have been added or edited since the window opened.
void store.load();

const SHOWN = 100;
const matches = computed(() =>
    // Chosen ones stay in reach without searching again.
    searchSkills(store.catalog, query.value).sort(
        (a, b) => Number(props.selected.includes(b.path)) - Number(props.selected.includes(a.path)),
    ),
);
const isDefault = (path: string) => store.defaults[props.projectId]?.includes(path) ?? false;
const size = (bytes: number) => `${Math.max(1, Math.round(bytes / 1024))} KB`;
</script>

<template>
    <aside class="border-line flex w-72 shrink-0 flex-col border-l" aria-label="Skills">
        <h2 class="border-line text-ink border-b px-3 py-2 font-semibold">Skills</h2>
        <label
            class="border-line hover:bg-panel-2 flex cursor-pointer items-start gap-2 border-b px-3 py-2"
            :title="store.folders.join('\n')"
        >
            <input
                type="checkbox"
                class="accent-ring mt-1"
                :checked="sendFolders"
                :disabled="!store.folders.length"
                @change="emit('toggleFolders')"
            />
            <span>
                <span class="text-ink block">Send skills directory in chat</span>
                <span class="text-faint block text-[11px]">
                    Adds the skill folders to your next message
                </span>
            </span>
        </label>
        <div class="border-line border-b px-3 py-2">
            <input
                v-model="query"
                type="search"
                autofocus
                placeholder="Search skills…"
                aria-label="Search skills"
                class="border-line bg-panel-2 text-ink w-full rounded-lg border px-3 py-1.5 text-[12px]"
            />
        </div>
        <div class="min-h-0 flex-1 overflow-y-auto">
            <p v-if="!store.folders.length" class="text-faint p-3">
                No skill folders yet.
                <button type="button" class="text-claude" @click="ui.view = 'settings'">
                    Add one in Settings
                </button>
            </p>
            <p v-else-if="!matches.length" class="text-faint p-3">No match.</p>
            <ul>
                <li
                    v-for="skill in matches.slice(0, SHOWN)"
                    :key="skill.path"
                    class="border-line hover:bg-panel-2 border-b px-3 py-2"
                >
                    <label
                        class="flex cursor-pointer items-start gap-2"
                        :title="`${skill.path}\n${skill.description}`"
                    >
                        <input
                            type="checkbox"
                            class="accent-ring mt-1"
                            :checked="selected.includes(skill.path)"
                            @change="emit('toggle', skill.path)"
                        />
                        <span class="min-w-0 flex-1">
                            <span class="text-ink block truncate">{{ skill.name }}</span>
                            <span class="text-faint line-clamp-2 text-[11px]">
                                {{ skill.description }}
                            </span>
                            <span
                                class="text-faint block font-mono text-[10px] break-all"
                                dir="ltr"
                            >
                                {{ skill.path }}
                            </span>
                        </span>
                    </label>
                    <div class="mt-1 flex items-center justify-between pl-6">
                        <span class="text-faint text-[11px]">{{ size(skill.size) }}</span>
                        <button
                            type="button"
                            class="rounded-full border px-2 text-[11px]"
                            :class="
                                isDefault(skill.path)
                                    ? 'border-ring text-claude'
                                    : 'border-line text-faint'
                            "
                            :aria-pressed="isDefault(skill.path)"
                            title="Ask for it when a session of this project starts"
                            @click="store.toggleDefault(projectId, skill.path)"
                        >
                            Default
                        </button>
                    </div>
                </li>
            </ul>
            <p v-if="matches.length > SHOWN" class="text-faint p-3">
                {{ matches.length - SHOWN }} more; narrow the search.
            </p>
        </div>
    </aside>
</template>
