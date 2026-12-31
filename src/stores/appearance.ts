import { usePreferredDark, useStorage } from "@vueuse/core";
import { defineStore } from "pinia";
import { computed, watchEffect } from "vue";

import { setZoom } from "@/lib/ipc";

export type Theme = "dark" | "light" | "system";
export const SCALES = [90, 100, 110, 125, 140, 150];
export const CHAT_SIZES = [13, 14, 15, 16, 18];

/** How the window looks. Kept in the window itself, so it applies before the core answers. */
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

    return { theme, scale, chatSize, shown, zoom };
});
