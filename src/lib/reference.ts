/** A path as written into a message: quoted if a space would break it apart. */
export function pathReference(path: string): string {
    return /\s/.test(path) ? `"${path}"` : path;
}
