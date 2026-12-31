import type { DirEntry } from "@/types/models";

export interface TreeRow {
    /** Relative to the folder's root. */
    path: string;
    name: string;
    depth: number;
    dir: boolean;
}

/** The visible rows of a tree whose folders are listed one at a time, as they are opened. */
export function treeRows(
    listing: (path: string) => DirEntry[] | undefined,
    open: (path: string) => boolean,
): TreeRow[] {
    const rows: TreeRow[] = [];
    const visit = (prefix: string, depth: number) => {
        for (const { name, dir } of listing(prefix) ?? []) {
            const path = prefix ? `${prefix}/${name}` : name;
            rows.push({ path, name, depth, dir });
            if (dir && open(path)) visit(path, depth + 1);
        }
    };
    visit("", 0);
    return rows;
}
