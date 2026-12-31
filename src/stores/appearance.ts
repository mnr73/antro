import { usePreferredDark, useStorage } from "@vueuse/core";
import { defineStore } from "pinia";
import { computed, watch, watchEffect } from "vue";

import { setZoom } from "@/lib/ipc";
import { local } from "@/lib/local";
import { isMuted, moveStoredSounds, setMuted } from "@/lib/sounds";

export type Theme = "dark" | "light" | "system";
export const SCALES = [90, 100, 110, 125, 140, 150];
export const CHAT_SIZES = [13, 14, 15, 16, 18];

/**
 * How the window looks. The window keeps a copy, so it applies at once; `preferences.json` is
 * what counts, and is read again whenever the window gets the focus.
 */
export const useAppearanceStore = defineStore("appearance", () => {
    const theme = useStorage<Theme>("antro.theme", "system");
    /** Percent; everything in the window scales with it. */
    const scale = useStorage("antro.scale", 110);
    /** Pixels, before scaling. */
    const chatSize = useStorage("antro.chatSize", 14);
    const prefersDark = usePreferredDark();
    const shown = computed(() =>
        theme.value === "system" ? (prefersDark.value ? "dark" : "light") : theme.value,
    );

    watchEffect(() => (document.documentElement.dataset.theme = shown.value));
    watchEffect(() =>
        document.documentElement.style.setProperty("--chat-size", `${chatSize.value}px`),
    );
    watchEffect(() => void setZoom(scale.value / 100));

    /** One step up or down the list of sizes. */
    function zoom(step: 1 | -1) {
        const next =
            step > 0
                ? SCALES.find((s) => s > scale.value)
                : [...SCALES].reverse().find((s) => s < scale.value);
        scale.value = next ?? scale.value;
    }

    const preferences = () => ({
        theme: theme.value,
        scale: scale.value,
        chatSize: chatSize.value,
        sounds: !isMuted(),
    });
    /** Nothing is written before the file has been read, or after it could not be. */
    let readable = false;
    const save = () => {
        if (readable) void local.setPreferences(preferences()).catch(() => {});
    };

    async function load() {
        try {
            const file = (await local.config()).preferences;
            readable = true;
            if (!file) return save();
            if (["dark", "light", "system"].includes(file.theme as string))
                theme.value = file.theme as Theme;
            if (SCALES.includes(file.scale as number)) scale.value = file.scale as number;
            if (CHAT_SIZES.includes(file.chatSize as number))
                chatSize.value = file.chatSize as number;
            if (typeof file.sounds === "boolean") setMuted(!file.sounds);
        } catch (err) {
            readable = false;
            console.warn("could not read the preferences", err);
        }
    }

    watch([theme, scale, chatSize], save);
    void moveStoredSounds()
        .catch(() => {})
        .then(load);
    globalThis.window?.addEventListener?.("focus", () => void load());

    return { theme, scale, chatSize, shown, zoom, save };
});
