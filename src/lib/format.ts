export function relativeTime(then: number, now = Date.now()): string {
    const minutes = Math.max(0, Math.floor((now - then) / 60_000));
    if (minutes < 1) return "now";
    if (minutes < 60) return `${minutes}m`;
    const hours = Math.floor(minutes / 60);
    return hours < 24 ? `${hours}h` : `${Math.floor(hours / 24)}d`;
}

export function folderName(path: string): string {
    return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}
