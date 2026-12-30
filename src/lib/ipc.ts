/** The only module that talks to the core. */
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

import type { AntroEvent } from "@/types/events";
import type { PathInfo, Project, ProjectInput, SessionSummary } from "@/types/models";

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
    if (!isTauri()) {
        return Promise.reject(new Error("The Antro core is only available in the desktop app."));
    }
    return invoke<T>(command, args);
}

export function errorMessage(err: unknown): string {
    if (typeof err === "object" && err !== null && "message" in err) {
        return String(err.message);
    }
    return String(err);
}

export const ipc = {
    listProjects: () => call<Project[]>("list_projects"),
    createProject: (input: ProjectInput) => call<Project>("create_project", { input }),
    updateProject: (id: string, input: ProjectInput) =>
        call<Project>("update_project", { id, input }),
    deleteProject: (id: string) => call<void>("delete_project", { id }),
    inspectPath: (path: string) => call<PathInfo>("inspect_path", { path }),
    listSessions: () => call<SessionSummary[]>("list_sessions"),
    emitTestEvent: (message: string) => call<void>("emit_test_event", { message }),
};

export async function pickFolder(): Promise<string | null> {
    return isTauri() ? await open({ directory: true, multiple: false }) : null;
}

export async function onAntroEvent(handler: (event: AntroEvent) => void): Promise<void> {
    if (isTauri()) {
        await listen<AntroEvent>("antro://event", (e) => handler(e.payload));
    }
}
