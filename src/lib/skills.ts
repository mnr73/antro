/** How selected skills are asked for: plain text, so any agent can follow it. */
const HEADER = "Before doing anything else, read these skill files in full and follow them:";
/** Where the agent may look for more skills by itself. */
const DIRECTORIES =
    "These are my skill directories (~ is the home folder). If you need a skill, search them for SKILL.md files:";

const block = (header: string, items: string[]) =>
    items.length ? `\n\n${header}\n${items.map((i) => `- ${i}`).join("\n")}` : "";

export function withSkills(text: string, paths: string[], directories: string[] = []): string {
    return text + block(DIRECTORIES, directories) + block(HEADER, paths);
}

/** Cuts the list under `header` off the end of a message. */
function cut(content: string, header: string): [string, string[]] {
    const at = content.lastIndexOf(`\n\n${header}\n`);
    if (at < 0) return [content, []];
    const lines = content.slice(at + header.length + 3).split("\n");
    if (!lines.every((l) => l.startsWith("- "))) return [content, []];
    return [content.slice(0, at), lines.map((l) => l.slice(2))];
}

/** Takes the request apart again, to show it as chips. */
export function splitSkills(content: string) {
    const [asked, paths] = cut(content, HEADER);
    const [text, directories] = cut(asked, DIRECTORIES);
    return { text, paths, directories };
}
