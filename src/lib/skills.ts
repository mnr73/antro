/** How selected skills are asked for: plain text, so any agent can follow it. */
const HEADER = "Before doing anything else, read these skill files in full and follow them:";

export function withSkills(text: string, paths: string[]): string {
    if (!paths.length) return text;
    return `${text}\n\n${HEADER}\n${paths.map((p) => `- ${p}`).join("\n")}`;
}

/** Takes the request apart again, to show it as chips. */
export function splitSkills(content: string): { text: string; paths: string[] } {
    const at = content.lastIndexOf(`\n\n${HEADER}\n`);
    if (at < 0) return { text: content, paths: [] };
    const lines = content.slice(at + HEADER.length + 3).split("\n");
    if (!lines.every((l) => l.startsWith("- "))) return { text: content, paths: [] };
    return { text: content.slice(0, at), paths: lines.map((l) => l.slice(2)) };
}
