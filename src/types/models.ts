import type { Role, SessionState, ToolStatus } from "./events";

export interface Project {
    id: string;
    name: string;
    description: string;
    path: string;
    preferredAgent: string | null;
    preferredModel: string | null;
    instructions: string;
    createdAt: number;
    updatedAt: number;
    accountId?: string | null;
}

export type ProjectInput = Pick<
    Project,
    | "name"
    | "description"
    | "path"
    | "preferredAgent"
    | "preferredModel"
    | "instructions"
    | "accountId"
>;

export interface GitInfo {
    root: string;
    branch: string | null;
    dirtyFiles: number;
}

export interface PathInfo {
    exists: boolean;
    git: GitInfo | null;
    instructionFiles: string[];
}

export type Approval = "ask" | "edits" | "auto" | "all";

export interface Session {
    id: string;
    projectId: string;
    projectName: string;
    title: string;
    agent: string;
    model: string | null;
    /** Missing while an older core is still running. */
    effort?: string | null;
    /** Missing while an older core is still running. */
    approval?: Approval;
    nativeSessionId: string | null;
    state: SessionState;
    cwd: string;
    createdAt: number;
    lastActivityAt: number;
    accountId?: string | null;
}

export interface NewSession {
    projectId: string;
    agent: string;
    title: string;
    model: string | null;
    effort?: string | null;
    accountId?: string | null;
    /** Present to give the session its own worktree of the project's repository. */
    worktree?: Setup | null;
    /** Other folders the agent may work in. */
    linked?: LinkedFolder[];
}

export interface AgentInfo {
    id: string;
    displayName: string;
    capabilities: {
        streaming: boolean;
        resume: boolean;
        modelSelection: boolean;
        permissions: boolean;
        multiDir: boolean;
        steering: boolean;
        approvals?: Approval[];
        accounts?: boolean;
        account: boolean;
    };
    detection: {
        installed: boolean;
        version: string | null;
        supported: boolean;
        signedIn: boolean | null;
    };
}

export type Entry =
    | { kind: "message"; id: string; role: Role; content: string }
    | {
          kind: "tool";
          id: string;
          name: string;
          input: unknown;
          status: ToolStatus;
          output: string;
      };

export interface PermissionRecord {
    sessionId: string;
    requestId: string;
    cwd: string;
    tool: string;
    /** JSON text of the tool input. */
    input: string;
    description: string;
    sessionScope: string | null;
    decision: string | null;
    requestedAt: number;
    decidedAt: number | null;
}

export interface PendingPermission {
    sessionId: string;
    requestId: string;
    tool: string;
    input: unknown;
    description: string;
    sessionScope: string | null;
}

export interface Fact {
    label: string;
    value: string;
}

export interface Meter {
    label: string;
    percent: number;
    resetsAt: string | null;
    severity: string;
}

export interface SlashCommand {
    name: string;
    description: string;
    hint: string;
}

export interface AccountReport {
    facts: Fact[];
    meters: Meter[];
    breakdown: Meter[];
    models: { id: string; name: string; description: string; efforts?: string[] }[];
    commands: SlashCommand[];
    unrecognised: Fact[];
    /** Missing while an older core is still running. */
    bonuses?: string[];
}

export interface Totals {
    turns: number;
    tokensIn: number;
    tokensOut: number;
    cost: number;
}

export interface UsageSummary {
    lastDay: Totals;
    lastWeek: Totals;
    allTime: Totals;
}

/** A conversation started in an agent's own terminal UI. */
export interface TerminalSession {
    agent: string;
    nativeId: string;
    title: string;
    cwd: string;
    updatedAt: number;
    accountId?: string | null;
}

/** An extra sign-in of an agent, kept in its own config folder. */
export interface Login {
    id: string;
    agent: string;
    name: string;
    configDir: string;
}

export interface Change {
    path: string;
    /** The previous name of a renamed file. */
    oldPath: string | null;
    /** `M`, `A`, `D`, `R` or `U` (conflict). */
    status: string;
    added: number | null;
    removed: number | null;
}

export interface Repo {
    root: string;
    name: string;
    branch: string | null;
    upstream: string | null;
    ahead: number;
    behind: number;
    staged: Change[];
    unstaged: Change[];
}

export interface Commit {
    hash: string;
    parents: string[];
    author: string;
    time: number;
    refs: string;
    subject: string;
    inSession: boolean;
}

export interface DirEntry {
    name: string;
    dir: boolean;
}

export interface FileMatch {
    root: string;
    path: string;
}

export type GitAction =
    | { kind: "stage" | "unstage"; paths: string[] }
    | { kind: "commit"; message: string }
    | { kind: "fetch" | "pull" | "push" };

export interface FileText {
    content: string;
    binary: boolean;
    truncated: boolean;
}

export interface Skill {
    name: string;
    description: string;
    /** The `SKILL.md` itself. */
    path: string;
    folder: string;
    size: number;
}

export interface SkillActivity {
    callId: string;
    name: string;
    path: string;
    action: "read" | "written";
}

/** What to do in a new worktree. */
export interface Setup {
    copy: string;
    run: string;
}

export interface LinkedFolder {
    path: string;
    worktree: Setup | null;
}

export interface SessionFolder {
    /** As chosen: the original, never the worktree. */
    repoPath: string;
    role: "project" | "linked";
    branch: string | null;
    worktreePath: string | null;
}

export type CreatedSession = Session & { warning: string | null };

export interface Browse {
    path: string;
    parent: string | null;
    dirs: string[];
}

export interface DetailItem {
    name: string;
    note: string | null;
    tokens: number | null;
}

export interface SessionDetails {
    context: { used: number; max: number; parts: DetailItem[] } | null;
    facts: { label: string; value: string }[];
    groups: { title: string; items: DetailItem[] }[];
}

export interface SessionTotals {
    tokensIn: number;
    tokensOut: number;
    cost: number | null;
    messages: number;
    toolCalls: number;
}
