import { defineStore } from "pinia";
import { ref } from "vue";

import { ipc } from "@/lib/ipc";
import type { AntroEvent, Role } from "@/types/events";
import type { Entry } from "@/types/models";

import { useSessionsStore } from "./sessions";

export const useChatStore = defineStore("chat", () => {
    /** Only sessions that have been opened are tracked. */
    const transcripts = ref<Record<string, Entry[]>>({});

    /** Unsent composer text, kept while the user looks elsewhere. */
    const drafts = ref<Record<string, string>>({});

    function message(entries: Entry[], id: string, role: Role) {
        let entry = entries.find((e) => e.kind === "message" && e.id === id);
        if (!entry) {
            entries.push({ kind: "message", id, role, content: "" });
            entry = entries[entries.length - 1];
        }
        return entry as Extract<Entry, { kind: "message" }>;
    }

    function apply(event: AntroEvent) {
        if (!("session_id" in event) || !event.session_id) return;
        const entries = transcripts.value[event.session_id];
        if (!entries) return;
        switch (event.type) {
            case "message.delta":
                message(entries, event.message_id, event.role).content += event.text_delta;
                break;
            case "message.complete":
                message(entries, event.message_id, event.role).content = event.content;
                break;
            case "tool.start":
                entries.push({
                    kind: "tool",
                    id: event.call_id,
                    name: event.name,
                    input: event.input,
                    status: "running",
                    output: "",
                });
                break;
            case "tool.end": {
                const tool = entries.find((e) => e.kind === "tool" && e.id === event.call_id);
                if (tool?.kind === "tool") {
                    tool.status = event.status;
                    tool.output = event.output;
                }
                break;
            }
        }
    }

    async function load(sessionId: string) {
        transcripts.value[sessionId] ??= [];
        const saved = await ipc.getTranscript(sessionId);
        const sessions = useSessionsStore();
        const state = sessions.sessions.find((s) => s.id === sessionId)?.state ?? "";
        // While a turn runs, keep what is still streaming and therefore not saved yet. Otherwise
        // the saved copy is the truth: a terminal's messages arrive under other ids.
        const known = new Set(saved.map((e) => `${e.kind}:${e.id}`));
        const live = sessions.isBusy(state)
            ? transcripts.value[sessionId].filter((e) => !known.has(`${e.kind}:${e.id}`))
            : [];
        const next = [...saved, ...live];
        if (JSON.stringify(next) !== JSON.stringify(transcripts.value[sessionId])) {
            transcripts.value[sessionId] = next;
        }
    }

    return { transcripts, drafts, load, apply };
});
