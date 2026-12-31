export interface DiffRow {
    kind: "file" | "hunk" | "add" | "del" | "same" | "note";
    text: string;
    old: number | null;
    new: number | null;
}

/** Rows of a unified diff, numbered on both sides. */
export function parseDiff(diff: string): DiffRow[] {
    const rows: DiffRow[] = [];
    let before = 0;
    let after = 0;
    let inHunk = false;
    const push = (
        kind: DiffRow["kind"],
        text: string,
        old: number | null = null,
        next: number | null = null,
    ) => rows.push({ kind, text, old, new: next });

    for (const line of diff.replace(/\n$/, "").split("\n")) {
        const hunk = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(line);
        if (hunk) {
            [before, after] = [Number(hunk[1]), Number(hunk[2])];
            inHunk = true;
            push("hunk", line);
        } else if (line.startsWith("diff --git ")) {
            inHunk = false;
            push("file", line.replace(/^diff --git a\/.* b\//, ""));
        } else if (!inHunk) {
            if (/^(Binary files|rename |new file|deleted file)/.test(line)) push("note", line);
        } else if (line.startsWith("+")) {
            push("add", line.slice(1), null, after++);
        } else if (line.startsWith("-")) {
            push("del", line.slice(1), before++);
        } else if (line.startsWith("\\")) {
            push("note", line.slice(2));
        } else {
            push("same", line.slice(1), before++, after++);
        }
    }
    return rows;
}
