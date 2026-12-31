<script setup lang="ts">
import { useSkillsStore } from "@/stores/skills";

export interface UsedSkill {
    name: string;
    path: string;
    action: "read" | "written";
}

defineProps<{ skills: UsedSkill[] }>();
const store = useSkillsStore();
const description = (path: string) => store.catalog.find((s) => s.path === path)?.description;
</script>

<template>
    <aside
        class="border-line flex w-72 shrink-0 flex-col overflow-y-auto border-l"
        aria-label="Used skills"
    >
        <h2 class="border-line text-ink border-b px-3 py-2 font-semibold">Used skills</h2>
        <p v-if="!skills.length" class="text-faint p-3">No skill read or written yet.</p>
        <ul>
            <li v-for="s in skills" :key="s.name" class="border-line border-b px-3 py-2">
                <div class="flex items-baseline gap-2">
                    <span class="text-ink min-w-0 flex-1 truncate">{{ s.name }}</span>
                    <span
                        class="shrink-0 rounded-full border px-2 text-[11px]"
                        :class="
                            s.action === 'written'
                                ? 'border-codex text-codex'
                                : 'border-ring text-claude'
                        "
                    >
                        {{ s.action }}
                    </span>
                </div>
                <p v-if="description(s.path)" class="text-mut mt-1 line-clamp-3 text-[12px]">
                    {{ description(s.path) }}
                </p>
                <p v-if="s.path" class="text-faint mt-1 font-mono text-[11px] break-all" dir="ltr">
                    {{ s.path }}
                </p>
            </li>
        </ul>
    </aside>
</template>
