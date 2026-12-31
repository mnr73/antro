<script setup lang="ts">
import Button from "@/components/ui/Button.vue";
import { CHAT_SIZES, SCALES, type Theme, useAppearanceStore } from "@/stores/appearance";

const appearance = useAppearanceStore();
const THEMES: Record<Theme, string> = { dark: "Dark", light: "Light", system: "System" };
const field = "border-line bg-panel-2 text-ink w-40 rounded-lg border px-3 py-1.5";
</script>

<template>
    <div class="flex flex-col gap-5">
        <div>
            <p class="text-ink mb-2">Theme</p>
            <div class="flex gap-2" role="group" aria-label="Theme">
                <Button
                    v-for="(label, key) in THEMES"
                    :key="key"
                    :variant="appearance.theme === key ? 'solid' : 'outline'"
                    size="sm"
                    :aria-pressed="appearance.theme === key"
                    @click="appearance.theme = key"
                >
                    {{ label }}
                </Button>
            </div>
        </div>
        <label class="flex flex-col items-start gap-2">
            <span class="text-ink">Interface size</span>
            <select v-model.number="appearance.scale" :class="field">
                <option v-for="s in SCALES" :key="s" :value="s">{{ s }}%</option>
            </select>
            <span class="text-faint text-[12px]">
                Also Ctrl + and Ctrl −. Ctrl 0 goes back to 100%.
            </span>
        </label>
        <label class="flex flex-col items-start gap-2">
            <span class="text-ink">Chat text size</span>
            <select v-model.number="appearance.chatSize" :class="field">
                <option v-for="s in CHAT_SIZES" :key="s" :value="s">{{ s }} px</option>
            </select>
        </label>
        <p class="border-line rounded-card prose-chat text-body border px-3 py-2">
            This is how messages look in the chat.
            <span dir="rtl" class="block">پیام‌های داخل گفت‌وگو این‌طور دیده می‌شوند.</span>
        </p>
    </div>
</template>
