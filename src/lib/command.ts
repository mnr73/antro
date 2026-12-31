/** Display helpers for tool calls. Nothing here changes what actually runs. */

/**
 * Puts each step of a one-line shell command on its own line, splitting only outside quotes,
 * where a line break means the same. Anything less simple is left exactly as written.
 */
export function formatCommand(command: string): string {
    if (/\n|<<|;;|#/.test(command)) return command;
    let out = "";
    let quote = "";
    for (let i = 0; i < command.length; i++) {
        const c = command[i];
        if (c === "\\" && quote !== "'") {
            out += c + (command[++i] ?? "");
            continue;
        }
        if (quote) {
            if (c === quote) quote = "";
            out += c;
            continue;
        }
        if (c === "'" || c === '"' || c === "`") quote = c;
        const pair = command.slice(i, i + 2);
        const operator =
            pair === "&&" || pair === "||"
                ? pair
                : c === ";" || (c === "|" && command[i - 1] !== ">")
                  ? c
                  : "";
        if (!operator) {
            out += c;
            continue;
        }
        out += operator;
        i += operator.length - 1;
        while (command[i + 1] === " ") i++;
        if (i + 1 < command.length) out += "\n  ";
    }
    return quote ? command : out;
}

export function formatTimeout(ms: number): string {
    const seconds = Math.round(ms / 1000);
    if (seconds < 60) return `${seconds}s`;
    const rest = seconds % 60;
    return rest ? `${Math.floor(seconds / 60)}m ${rest}s` : `${seconds / 60}m`;
}
