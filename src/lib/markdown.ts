import hljs from "highlight.js/lib/common";
import MarkdownIt from "markdown-it";

import { textDirection } from "@/lib/direction";

/** Raw HTML stays off: agent output is untrusted and rendered with v-html. */
const md = new MarkdownIt({
    html: false,
    linkify: true,
    highlight: (code, language) =>
        hljs.getLanguage(language) ? hljs.highlight(code, { language }).value : "",
});
// Remote images would let a reply reach the network just by being displayed.
md.disable("image");

type Token = ReturnType<typeof md.parse>[number];

const BLOCK =
    /^(paragraph|heading|bullet_list|ordered_list|list_item|blockquote|table|th|td)_open$/;

/** The words inside the block opened at `start`, leaving code out of the count. */
function prose(tokens: Token[], start: number): string {
    const open = tokens[start];
    let text = "";
    for (const token of tokens.slice(start + 1)) {
        if (token.level === open.level && token.nesting === -1) break;
        for (const child of token.children ?? []) {
            if (child.type === "text") text += `${child.content} `;
        }
    }
    return text;
}

/** Each block gets its own direction; code stays left to right (ADR 0005). */
md.core.ruler.push("bidi", (state) => {
    state.tokens.forEach((token, i) => {
        if (BLOCK.test(token.type)) token.attrSet("dir", textDirection(prose(state.tokens, i)));
        if (token.type === "fence" || token.type === "code_block") token.attrSet("dir", "ltr");
        for (const child of token.children ?? []) {
            if (child.type === "code_inline" || child.type === "link_open") {
                child.attrSet("dir", "ltr");
            }
        }
    });
});

export function renderMarkdown(source: string): string {
    return md.render(source);
}
