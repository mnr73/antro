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

const words = (text: string) => ` ${text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ")} `;

/** Whether the letters of `term` appear in `text` in this order. */
function scattered(term: string, text: string): boolean {
    let at = 0;
    for (const letter of term) {
        at = text.indexOf(letter, at) + 1;
        if (!at) return false;
    }
    return true;
}

/** How well one word of a query fits a skill; 0 if it does not. */
function score(term: string, name: string, path: string, description: string): number {
    if (name.includes(` ${term}`)) return 6;
    if (name.includes(term)) return 5;
    if (description.includes(` ${term}`)) return 4;
    if (path.includes(term)) return 3;
    if (description.includes(term)) return 2;
    // Letters left out, as in "dsgn"; within the name only, or nearly anything would match.
    return term.length > 2 && name.split(" ").some((word) => scattered(term, word)) ? 1 : 0;
}

/** The skills that fit every word of the query, in any order, best first. */
export function searchSkills<T extends { name: string; path: string; description: string }>(
    skills: T[],
    query: string,
): T[] {
    const terms = words(query).split(" ").filter(Boolean);
    return skills
        .map((skill) => {
            const [name, path, description] = [skill.name, skill.path, skill.description].map(
                words,
            );
            const scores = terms.map((term) => score(term, name!, path!, description!));
            return { skill, scores, total: scores.reduce((a, b) => a + b, 0) };
        })
        .filter(({ scores }) => scores.every(Boolean))
        .sort((a, b) => b.total - a.total)
        .map(({ skill }) => skill);
}
