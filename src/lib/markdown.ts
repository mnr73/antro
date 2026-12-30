import hljs from "highlight.js/lib/common";
import MarkdownIt from "markdown-it";

/** Raw HTML stays off: agent output is untrusted and rendered with v-html. */
const md = new MarkdownIt({
    html: false,
    linkify: true,
    highlight: (code, language) =>
        hljs.getLanguage(language) ? hljs.highlight(code, { language }).value : "",
});
// Remote images would let a reply reach the network just by being displayed.
md.disable("image");

/** Each block picks its own direction; code stays left to right (ADR 0005). */
md.core.ruler.push("bidi", (state) => {
    for (const token of state.tokens) {
        if (
            /^(paragraph|heading|bullet_list|ordered_list|list_item|blockquote|table)_open$/.test(
                token.type,
            )
        ) {
            token.attrSet("dir", "auto");
        }
        if (token.type === "th_open" || token.type === "td_open") token.attrSet("dir", "auto");
        if (token.type === "fence" || token.type === "code_block") token.attrSet("dir", "ltr");
        for (const child of token.children ?? []) {
            if (child.type === "code_inline" || child.type === "link_open") {
                child.attrSet("dir", "ltr");
            }
        }
    }
});

export function renderMarkdown(source: string): string {
    return md.render(source);
}
