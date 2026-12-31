<script setup lang="ts">
import hljs from "highlight.js/lib/common";
import { computed } from "vue";
import Denied from "~icons/lucide/ban";
import Ok from "~icons/lucide/check";
import Running from "~icons/lucide/loader-circle";
import Stopped from "~icons/lucide/square";
import Failed from "~icons/lucide/x";

import { formatCommand, formatTimeout } from "@/lib/command";
import { textDirection } from "@/lib/direction";
import { revealControls } from "@/lib/format";
import type { Entry, SkillActivity } from "@/types/models";

import CopyButton from "./CopyButton.vue";

const props = defineProps<{
    tool: Extract<Entry, { kind: "tool" }>;
    /** Skills this call read or wrote. */
    skills?: SkillActivity[];
}>();

/** The most telling argument, whatever the tool calls it. */
const target = computed(() => {
    const input = (props.tool.input ?? {}) as Record<string, unknown>;
    const value = ["command", "file_path", "path", "pattern", "query", "url", "description"]
        .map((key) => input[key])
        .find((v) => typeof v === "string");
    return (value as string | undefined) ?? "";
});

/** As it ran, not as reformatted for display. */
const command = computed(() => {
    const value = (props.tool.input as Record<string, unknown> | null)?.command;
    return typeof value === "string" ? value : "";
});

const detail = computed(() => {
    const input = (props.tool.input ?? {}) as Record<string, unknown>;
    const { command, description, timeout, ...rest } = input;
    return {
        description: typeof description === "string" ? revealControls(description) : "",
        timeout: typeof timeout === "number" ? formatTimeout(timeout) : "",
        // highlight.js escapes its input, so the result is safe to insert.
        command:
            typeof command === "string"
                ? hljs.highlight(formatCommand(revealControls(command)), { language: "bash" }).value
                : "",
        fields: Object.entries(rest).map(([name, value]) => ({
            name: name.replaceAll("_", " "),
            value: revealControls(
                typeof value === "string" ? value : JSON.stringify(value, null, 2),
            ),
        })),
    };
});

const STATUS = {
    running: { icon: Running, label: "Running", style: "text-mut animate-spin" },
    ok: { icon: Ok, label: "Done", style: "text-ok" },
    error: { icon: Failed, label: "Failed", style: "text-warn" },
    denied: { icon: Denied, label: "Denied", style: "text-warn" },
    stopped: { icon: Stopped, label: "Stopped", style: "text-faint" },
};
</script>

<template>
    <details class="border-line rounded-card border">
        <summary class="flex cursor-pointer items-center gap-2.5 px-3 py-2">
            <component
                :is="STATUS[tool.status].icon"
                class="size-3.5 shrink-0"
                :class="STATUS[tool.status].style"
            />
            <span class="text-ink shrink-0">{{ tool.name }}</span>
            <span class="text-mut min-w-0 flex-1 truncate font-mono text-[12px]" dir="ltr">
                {{ target }}
            </span>
            <span
                v-for="s in skills"
                :key="`${s.action}:${s.name}`"
                class="shrink-0 rounded-full border px-2 text-[11px]"
                :class="
                    s.action === 'written' ? 'border-codex text-codex' : 'border-ring text-claude'
                "
                :title="s.path"
            >
                Skill {{ s.action }}: {{ s.name }}
            </span>
            <span class="text-faint text-[12px]">{{ STATUS[tool.status].label }}</span>
        </summary>
        <div class="border-line border-t text-[12px]">
            <div
                v-if="detail.description || detail.timeout"
                class="flex items-start gap-3 px-3 py-2"
            >
                <p class="text-ink min-w-0 flex-1" :dir="textDirection(detail.description)">
                    {{ detail.description }}
                </p>
                <span
                    v-if="detail.timeout"
                    class="border-line text-mut shrink-0 rounded-full border px-2 font-mono"
                >
                    timeout {{ detail.timeout }}
                </span>
            </div>
            <div class="bg-code font-mono" dir="ltr">
                <pre
                    v-if="detail.command"
                    class="text-body max-h-60 overflow-auto px-3 py-2 break-words whitespace-pre-wrap"
                    v-html="detail.command"
                />
                <dl v-if="detail.fields.length" class="px-3 py-2">
                    <div v-for="field in detail.fields" :key="field.name" class="py-0.5">
                        <dt class="text-faint">{{ field.name }}</dt>
                        <dd
                            class="text-body max-h-40 overflow-auto break-words whitespace-pre-wrap"
                        >
                            {{ field.value }}
                        </dd>
                    </div>
                </dl>
                <pre
                    v-if="tool.output"
                    class="border-line text-mut max-h-72 overflow-auto border-t px-3 py-2 whitespace-pre-wrap"
                    >{{ tool.output }}</pre>
                <div
                    v-if="tool.output || command"
                    class="border-line flex flex-wrap gap-2 border-t px-2 py-1"
                >
                    <CopyButton v-if="command" :text="command" label="Copy command" />
                    <CopyButton v-if="tool.output" :text="tool.output" label="Copy output" />
                </div>
            </div>
        </div>
    </details>
</template>
