import { timeUntil } from "@/lib/format";
import type { AccountReport } from "@/types/models";

export interface UsageBadge {
    text: string;
    title: string;
    tone: "warn" | "bonus";
}

/** What is worth knowing about a provider's limits while chatting with it. */
export function usageBadges(report: AccountReport | null): UsageBadge[] {
    if (!report) return [];
    const bonuses = (report.bonuses ?? []).map((name): UsageBadge => ({
        text: `Offer: ${name}`,
        title: "Reported by the CLI. Open Providers for details.",
        tone: "bonus",
    }));
    const limits = report.meters
        .filter((meter) => meter.severity !== "normal")
        .map((meter): UsageBadge => ({
            text: `${meter.label}: ${Math.round(meter.percent)}%`,
            title: meter.resetsAt ? `Resets ${timeUntil(meter.resetsAt)}` : "Close to the limit",
            tone: "warn",
        }));
    return [...bonuses, ...limits];
}
