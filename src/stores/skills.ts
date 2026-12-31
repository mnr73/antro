import { defineStore } from "pinia";
import { reactive, ref } from "vue";

import { errorMessage, ipc } from "@/lib/ipc";
import type { Skill, SkillActivity } from "@/types/models";

const FOLDERS = "skill_folders";
const parse = (value: string | null): string[] => {
    try {
        return JSON.parse(value ?? "[]") as string[];
    } catch {
        return [];
    }
};

export const useSkillsStore = defineStore("skills", () => {
    const folders = ref<string[]>([]);
    const catalog = ref<Skill[]>([]);
    const error = ref<string | null>(null);
    /** Skills each project asks for when a session starts. */
    const defaults = reactive<Record<string, string[]>>({});
    /** Chosen for the next message of a session; unset until the reader touches it. */
    const chosen = reactive<Record<string, string[]>>({});
    /** Sessions whose next message lists the skill folders. */
    const sendFolders = reactive<Record<string, boolean>>({});
    const activity = reactive<Record<string, SkillActivity[]>>({});

    async function load() {
        try {
            folders.value = parse(await ipc.getSetting(FOLDERS));
            catalog.value = await ipc.listSkills();
            error.value = null;
        } catch (err) {
            error.value = errorMessage(err);
        }
    }

    async function setFolders(next: string[]) {
        await ipc.setSetting(FOLDERS, JSON.stringify([...new Set(next)]));
        await load();
    }

    async function loadDefaults(projectId: string) {
        const value = await ipc.getSetting(`project_skills:${projectId}`).catch(() => null);
        defaults[projectId] = parse(value);
    }

    async function toggleDefault(projectId: string, path: string) {
        const current = defaults[projectId] ?? [];
        const next = current.includes(path)
            ? current.filter((p) => p !== path)
            : [...current, path];
        defaults[projectId] = next;
        await ipc.setSetting(`project_skills:${projectId}`, JSON.stringify(next));
    }

    async function loadActivity(sessionId: string) {
        // An older core has no such call; there is then nothing to mark.
        activity[sessionId] = await ipc.sessionSkills(sessionId).catch(() => []);
    }

    /** A registered skill's name, or its folder's for one that is not. */
    const nameOf = (path: string) =>
        catalog.value.find((s) => s.path === path)?.name ?? path.split("/").at(-2) ?? path;

    return {
        folders,
        catalog,
        error,
        defaults,
        chosen,
        sendFolders,
        activity,
        load,
        setFolders,
        loadDefaults,
        toggleDefault,
        loadActivity,
        nameOf,
    };
});
