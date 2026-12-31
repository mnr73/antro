import { ipc } from "@/lib/ipc";
import type { Setup } from "@/types/models";

const key = (path: string) => `worktree_setup:${path}`;

/** What was asked for the last time a worktree of this folder was made. */
export async function loadSetup(path: string): Promise<Setup> {
    const saved = await ipc.getSetting(key(path)).catch(() => null);
    try {
        return { copy: ".env*", run: "", ...(JSON.parse(saved ?? "{}") as Partial<Setup>) };
    } catch {
        return { copy: ".env*", run: "" };
    }
}

export async function saveSetup(path: string, setup: Setup) {
    await ipc.setSetting(key(path), JSON.stringify(setup));
}
