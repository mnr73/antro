const RTL = /[\p{Script=Arabic}\p{Script=Hebrew}]/gu;
const LETTER = /\p{L}/gu;

/**
 * Direction of a block of prose. `dir="auto"` looks only at the first letter, so a
 * Persian sentence opening with a product name would be laid out left to right.
 */
export function textDirection(text: string): "rtl" | "ltr" {
    const rtl = text.match(RTL)?.length ?? 0;
    const letters = text.match(LETTER)?.length ?? 0;
    // Technical Persian is full of English terms, so a third is already Persian.
    return rtl > 0 && rtl * 3 >= letters ? "rtl" : "ltr";
}
