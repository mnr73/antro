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

/** Makes invisible direction controls visible, so text cannot be reordered on screen. */
export function revealControls(text: string): string {
    return text.replace(
        /[\u061c\u200b\u200e\u200f\u202a-\u202e\u2066-\u2069\ufeff]/g,
        (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, "0")}`,
    );
}

const compact = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });
export const compactNumber = (value: number) => compact.format(value);

/** "in 3h 20m", for a limit that resets at `iso`. */
export function timeUntil(iso: string, now = Date.now()): string {
    const minutes = Math.round((Date.parse(iso) - now) / 60_000);
    if (Number.isNaN(minutes)) return iso;
    if (minutes <= 0) return "now";
    const days = Math.floor(minutes / 1440);
    const hours = Math.floor((minutes % 1440) / 60);
    if (days) return `in ${days}d ${hours}h`;
    return hours ? `in ${hours}h ${minutes % 60}m` : `in ${minutes}m`;
}
