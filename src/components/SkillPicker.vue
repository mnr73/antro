<script setup lang="ts">
import { onClickOutside } from "@vueuse/core";
import { computed, ref, useTemplateRef, watch } from "vue";

import Button from "@/components/ui/Button.vue";
import { useSkillsStore } from "@/stores/skills";
import { useUiStore } from "@/stores/ui";

const props = defineProps<{ projectId: string; selected: string[] }>();
const emit = defineEmits<{ toggle: [path: string] }>();

const store = useSkillsStore();
const ui = useUiStore();
const open = ref(false);
const query = ref("");
const root = useTemplateRef("root");
onClickOutside(root, () => (open.value = false));
// Skills may have been added or edited since the window opened.
watch(open, (value) => value && void store.load());

const SHOWN = 100;
const matches = computed(() => {
    const needle = query.value.trim().toLowerCase();
    const found = store.catalog.filter(
        (s) =>
            s.name.toLowerCase().includes(needle) || s.description.toLowerCase().includes(needle),
    );
    // Chosen ones stay in reach without searching again.
    return found.sort(
        (a, b) => Number(props.selected.includes(b.path)) - Number(props.selected.includes(a.path)),
    );
});
const isDefault = (path: string) => store.defaults[props.projectId]?.includes(path) ?? false;
const size = (bytes: number) => `${Math.max(1, Math.round(bytes / 1024))} KB`;
</script>

<template>
    <div ref="root" class="relative" @keydown.esc="open = false">
        <Button variant="outline" size="sm" :aria-expanded="open" @click="open = !open">
            Skills
            <span v-if="selected.length" class="text-claude ml-1">{{ selected.length }}</span>
        </Button>
        <div
            v-if="open"
            class="bg-panel border-line-2 rounded-card absolute bottom-full left-0 z-30 mb-2 flex w-[420px] flex-col border p-2"
        >
            <input
                v-model="query"
                type="search"
                autofocus
                placeholder="Search skills…"
                aria-label="Search skills"
                class="border-line bg-panel-2 text-ink mb-2 rounded-lg border px-3 py-1.5 text-[12px]"
                @keydown.enter.prevent
            />
            <div class="max-h-72 overflow-y-auto">
                <p v-if="!store.folders.length" class="text-faint px-2 py-1">
                    No skill folders yet.
                    <button type="button" class="text-claude" @click="ui.view = 'settings'">
                        Add one in Settings
                    </button>
                </p>
                <p v-else-if="!matches.length" class="text-faint px-2 py-1">No match.</p>
                <div
                    v-for="skill in matches.slice(0, SHOWN)"
                    :key="skill.path"
                    class="rounded-control hover:bg-panel-2 flex items-start gap-2 px-2 py-1"
                >
                    <label class="flex min-w-0 flex-1 cursor-pointer items-start gap-2">
                        <input
                            type="checkbox"
                            class="accent-ring mt-1"
                            :checked="selected.includes(skill.path)"
                            @change="emit('toggle', skill.path)"
                        />
                        <span class="min-w-0" :title="`${skill.path}\n${skill.description}`">
                            <span class="text-ink block truncate">{{ skill.name }}</span>
                            <span class="text-faint block truncate text-[11px]">
                                {{ skill.description }}
                            </span>
                        </span>
                    </label>
                    <span class="text-faint shrink-0 text-[11px]">{{ size(skill.size) }}</span>
                    <button
                        type="button"
                        class="shrink-0 rounded-full border px-2 text-[11px]"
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
                <p v-if="matches.length > SHOWN" class="text-faint px-2 py-1">
                    {{ matches.length - SHOWN }} more; narrow the search.
                </p>
            </div>
        </div>
    </div>
</template>
