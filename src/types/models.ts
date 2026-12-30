import type { SessionState } from "./events";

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
}

export type ProjectInput = Pick<
    Project,
    "name" | "description" | "path" | "preferredAgent" | "preferredModel" | "instructions"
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

export interface SessionSummary {
    id: string;
    projectId: string;
    projectName: string;
    title: string;
    agent: string;
    state: SessionState;
    createdAt: number;
    lastActivityAt: number;
}
