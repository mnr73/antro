/** Display identity only; behaviour comes from adapter capabilities. */
const AGENTS: Record<string, { name: string; dot: string }> = {
    claude: { name: "Claude Code", dot: "bg-claude" },
    opencode: { name: "OpenCode", dot: "bg-open" },
    codex: { name: "Codex CLI", dot: "bg-codex" },
    gemini: { name: "Gemini CLI", dot: "bg-gemini" },
};

export const AGENT_IDS = Object.keys(AGENTS);

export function agentIdentity(id: string) {
    return AGENTS[id] ?? { name: id, dot: "bg-custom" };
}
