/** The only module that talks to the core. */
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";

import type { AntroEvent, Decision } from "@/types/events";
import type {
    AccountReport,
    AgentInfo,
    Entry,
    Login,
    NewSession,
    PathInfo,
    PermissionRecord,
    Project,
    ProjectInput,
    Session,
    TerminalSession,
    UsageSummary,
} from "@/types/models";

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
    if (!isTauri()) {
        return Promise.reject(new Error("The Antro core is only available in the desktop app."));
    }
    // The window only relays: the core is its own process.
    return invoke<T>("core_call", { method: command, params: args });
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
    listSessions: () => call<Session[]>("list_sessions"),
    listAgents: () => call<AgentInfo[]>("list_agents"),
    agentAccount: (agent: string, accountId: string | null) =>
        call<AccountReport>("agent_account", { agent, accountId }),
    agentUsage: (agent: string, accountId: string | null) =>
        call<UsageSummary>("agent_usage", { agent, accountId }),
    listAccounts: () => call<Login[]>("list_accounts"),
    addAccount: (agent: string, name: string, configDir: string) =>
        call<Login>("add_account", { agent, name, configDir }),
    removeAccount: (id: string) => call<void>("remove_account", { id }),
    accountSignedIn: (id: string) => call<boolean | null>("account_signed_in", { id }),
    createSession: (input: NewSession) => call<Session>("create_session", { input }),
    terminalSessions: () => call<TerminalSession[]>("terminal_sessions"),
    importSession: (agent: string, nativeId: string) =>
        call<Session>("import_session", { agent, nativeId }),
    restartCore: () => call<void>("shutdown"),
    configureSession: (
        sessionId: string,
        model: string | null,
        effort: string | null,
        approval: string | null,
    ) => call<void>("configure_session", { sessionId, model, effort, approval }),
    renameSession: (sessionId: string, title: string) =>
        call<void>("rename_session", { sessionId, title }),
    sendMessage: (sessionId: string, text: string) =>
        call<void>("send_message", { sessionId, text }),
    stopSession: (sessionId: string) => call<void>("stop_session", { sessionId }),
    deleteSession: (sessionId: string) => call<void>("delete_session", { sessionId }),
    getTranscript: (sessionId: string) => call<Entry[]>("get_transcript", { sessionId }),
    respondPermission: (sessionId: string, requestId: string, decision: Decision) =>
        call<void>("respond_permission", { sessionId, requestId, decision }),
    pendingPermissions: () => call<PermissionRecord[]>("pending_permissions"),
    permissionLog: () => call<PermissionRecord[]>("permission_log"),
    emitTestEvent: (message: string) => call<void>("emit_test_event", { message }),
};

export async function openExternal(url: string): Promise<void> {
    if (isTauri()) await openUrl(url);
}

export async function pickFolder(): Promise<string | null> {
    return isTauri() ? await open({ directory: true, multiple: false }) : null;
}

export async function onAntroEvent(handler: (event: AntroEvent) => void): Promise<void> {
    if (isTauri()) {
        await listen<AntroEvent>("antro://event", (e) => handler(e.payload));
    }
}

/** Runs each time the window connects to a core, including after a restart of either. */
export async function onCoreConnected(handler: (outdated: boolean) => void): Promise<void> {
    if (isTauri()) {
        await listen<{ outdated: boolean }>("antro://core", (e) => handler(e.payload.outdated));
    }
}
