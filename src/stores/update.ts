import { relaunch } from "@tauri-apps/plugin-process";
import { type Update, check } from "@tauri-apps/plugin-updater";
import { defineStore } from "pinia";
import { computed, ref, shallowRef } from "vue";

import { errorMessage } from "@/lib/ipc";

export type UpdateState = "idle" | "checking" | "current" | "available" | "installing" | "error";

/** Updates come from the GitHub releases and are only installed when their signature matches. */
export const useUpdateStore = defineStore("update", () => {
    const state = ref<UpdateState>("idle");
    const update = shallowRef<Update | null>(null);
    const error = ref<string | null>(null);
    const percent = ref<number | null>(null);
    const version = computed(() => update.value?.version ?? null);

    async function lookForUpdate({ quiet = false } = {}) {
        if (state.value === "checking" || state.value === "installing") return;
        state.value = "checking";
        error.value = null;
        try {
            update.value = await check();
            state.value = update.value ? "available" : "current";
        } catch (err) {
            // Offline at start is not worth telling anyone about.
            state.value = quiet ? "idle" : "error";
            error.value = quiet ? null : errorMessage(err);
        }
    }

    async function install() {
        if (!update.value) return;
        state.value = "installing";
        error.value = null;
        percent.value = null;
        let total = 0;
        let received = 0;
        try {
            await update.value.downloadAndInstall((event) => {
                if (event.event === "Started") total = event.data.contentLength ?? 0;
                if (event.event === "Progress") {
                    received += event.data.chunkLength;
                    if (total) percent.value = Math.min(100, Math.round((received / total) * 100));
                }
            });
            await relaunch();
        } catch (err) {
            state.value = "available";
            error.value = errorMessage(err);
        }
    }

    return { state, version, error, percent, lookForUpdate, install };
});
