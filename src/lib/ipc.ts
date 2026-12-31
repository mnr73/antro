/** The only module that talks to the core. */
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";

import type { AntroEvent, Decision } from "@/types/events";
import type {
    AccountReport,
    AgentInfo,
    Browse,
    Commit,
    CreatedSession,
    DirEntry,
    Entry,
    FileMatch,
    FileText,
    GitAction,
    LinkedFolder,
    Login,
    NewSession,
    PathInfo,
    PermissionRecord,
    Project,
    ProjectInput,
    Repo,
    Session,
    SessionDetails,
    SessionFolder,
    SessionTotals,
    Skill,
    SkillActivity,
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
    browseDirs: (path: string | null) => call<Browse>("browse_dirs", { path }),
    inspectPath: (path: string) => call<PathInfo>("inspect_path", { path }),
    listSessions: () => call<Session[]>("list_sessions"),
    listAgents: () => call<AgentInfo[]>("list_agents"),
    agentAccount: (agent: string, accountId: string | null) =>
        call<AccountReport>("agent_account", { agent, accountId }),
    agentUsage: (agent: string, accountId: string | null) =>
        call<UsageSummary>("agent_usage", { agent, accountId }),
    sessionRepos: (sessionId: string) => call<Repo[]>("session_repos", { sessionId }),
    fileDiff: (sessionId: string, root: string, path: string, staged: boolean) =>
        call<FileText>("file_diff", { sessionId, root, path, staged }),
    gitAction: (sessionId: string, root: string, action: GitAction) =>
        call<string>("git_action", { sessionId, root, action }),
    repoCommits: (sessionId: string, root: string, limit: number) =>
        call<Commit[]>("repo_commits", { sessionId, root, limit }),
    commitDiff: (sessionId: string, root: string, hash: string) =>
        call<FileText>("commit_diff", { sessionId, root, hash }),
    fileRoots: (sessionId: string) => call<string[]>("file_roots", { sessionId }),
    listDir: (sessionId: string, root: string, path: string) =>
        call<DirEntry[]>("list_dir", { sessionId, root, path }),
    searchFiles: (sessionId: string, query: string) =>
        call<FileMatch[]>("search_files", { sessionId, query }),
    readFile: (sessionId: string, root: string, path: string) =>
        call<FileText>("read_file", { sessionId, root, path }),
    getSetting: (key: string) => call<string | null>("get_setting", { key }),
    setSetting: (key: string, value: string) => call<void>("set_setting", { key, value }),
    listSkills: () => call<Skill[]>("list_skills"),
    sessionSkills: (sessionId: string) => call<SkillActivity[]>("session_skills", { sessionId }),
    listAccounts: () => call<Login[]>("list_accounts"),
    addAccount: (agent: string, name: string, configDir: string) =>
        call<Login>("add_account", { agent, name, configDir }),
    removeAccount: (id: string) => call<void>("remove_account", { id }),
    accountSignedIn: (id: string) => call<boolean | null>("account_signed_in", { id }),
    createSession: (input: NewSession) => call<CreatedSession>("create_session", { input }),
    sessionTotals: (sessionId: string) => call<SessionTotals>("session_totals", { sessionId }),
    sessionDetails: (sessionId: string) => call<SessionDetails>("session_details", { sessionId }),
    sessionFolders: (sessionId: string) => call<SessionFolder[]>("session_folders", { sessionId }),
    attachFolder: (sessionId: string, folder: LinkedFolder) =>
        call<string | null>("attach_folder", { sessionId, folder }),
    detachFolder: (sessionId: string, path: string) =>
        call<void>("detach_folder", { sessionId, path }),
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
    queueMessage: (sessionId: string, text: string) =>
        call<void>("queue_message", { sessionId, text }),
    queuedMessages: (sessionId: string) =>
        call<{ id: string; content: string }[]>("queued_messages", { sessionId }),
    unqueueMessage: (sessionId: string, id: string) =>
        call<void>("unqueue_message", { sessionId, id }),
    steerMessage: (sessionId: string, text: string) =>
        call<void>("steer_message", { sessionId, text }),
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

let onServer = false;
let remotePicker: (() => Promise<string | null>) | null = null;
export const setRemotePicker = (picker: () => Promise<string | null>) => (remotePicker = picker);

/** Points the window at a server over SSH, or back at this computer with `null`. */
export async function connectMachine(destination: string | null): Promise<void> {
    if (!isTauri()) return;
    await invoke("connect_machine", { destination });
    onServer = destination !== null;
}

/** A folder on whichever machine is in use. */
export async function pickFolder(): Promise<string | null> {
    if (!isTauri()) return null;
    if (onServer) return (await remotePicker?.()) ?? null;
    return await open({ directory: true, multiple: false });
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

/** Files dropped onto the window from outside, as absolute paths. Returns how to stop. */
export async function onFilesDropped(handler: (paths: string[]) => void): Promise<() => void> {
    if (!isTauri()) return () => {};
    return getCurrentWebview().onDragDropEvent((e) => {
        // Files of this computer mean nothing to an agent on a server.
        if (e.payload.type === "drop" && !onServer) handler(e.payload.paths);
    });
}

/** Scales the whole window, layout included. */
export async function setZoom(factor: number): Promise<void> {
    if (isTauri()) await getCurrentWebview().setZoom(factor);
}
