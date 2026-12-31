# Antro design system — "Orbit"

The locked visual direction. Dark, calm, precise console. Reference: the offline
[Orbit export](orbit-workspace-tabs.html) and [screenshots](screenshots/). Build with these
tokens; do not reintroduce card-soup, gradients-as-decoration, or emoji icons.

## Principles

- **One large rounded panel** on a near-black canvas; structure comes from **thin dividers**,
  not nested cards.
- **Slim icon rail** (62px) + **search-first** top bar (⌘K). The panel is the workspace.
- **A distinct colour per agent**; **coral is reserved for warnings/approvals only**.
- Spend boldness in one place (the chart / the approval card); keep everything else quiet.
- Real SVG icons (Lucide-style, 1.8 stroke), never emoji. Sentence case, no ALL-CAPS eyebrows.
- Type carries hierarchy before boxes do. Numbers use tabular figures.

## Colour tokens

```css
:root {
  /* surfaces */
  --bg:      #0a0c11;   /* app canvas */
  --panel:   #11141b;   /* the main panel */
  --panel-2: #171b24;   /* raised / inputs */
  --code:    #0a0d12;   /* code blocks */
  --line:    rgba(255,255,255,.07);
  --line-2:  rgba(255,255,255,.13);

  /* text */
  --ink:   #eef1f7;     /* primary */
  --body:  #d5dbe6;     /* prose */
  --mut:   #8b94a7;     /* secondary */
  --faint: #7d879b;     /* tertiary / meta; 4.5:1 on the panel */

  /* agent category colours (identity, not decoration) */
  --c-claude: #8b9cff;  /* periwinkle */
  --c-open:   #3ecf9a;  /* mint */
  --c-codex:  #e6c069;  /* gold */
  --c-gemini: #46bfe6;  /* sky */
  --c-custom: #f08bb4;  /* pink */

  /* semantic */
  --ok:   #3ecf9a;      /* running / success */
  --warn: #ff6b5b;      /* coral — warnings & approvals ONLY */
  --ring: #8b9cff;      /* focus */

  /* diff */
  --add: #6fe0b6;  --add-bg: rgba(62,207,154,.085);
  --del: #ff9588;  --del-bg: rgba(255,107,91,.10);
}
```

Repo lanes in multi-repo Git reuse the agent palette as repo identity:
`erp-system` mint, `erp-design-system` gold, `api-contracts` periwinkle.

## Typography

- **UI / prose:** `Geist` (400/500/600/700).
- **Code / data / paths / hashes:** `Geist Mono` (400/500/600), tabular figures.
- **Persian/Arabic chat content only:** `Vazirmatn` (400/500), larger line-height (~1.9).
  The UI chrome stays Geist/English.
- Scale: panel title 20/600; session title 17/600; section head 13/600; body 13–13.5;
  meta 12 (nothing smaller); code 12. Display numbers 26/600.

## Geometry & spacing

- Radii: main panel **12**; cards/blocks **12–14**; controls **8–10**; pills 999.
- Spacing rhythm 4/8. Rail 62; top bar 56; panel margin 0 8 8.
- Dividers 1px `--line`; raised borders `--line-2`. Shadows only on the main panel
  (`0 24px 60px rgba(0,0,0,.35)`) and floating cards.
- Status pills: tinted bg (colour at ~12%) + coloured dot + label.

## Components

- **Icon rail:** 38px targets, active = `--panel-2` bg + ink icon; inactive `#66718a`.
- **Search bar:** 42px, `--panel` bg, `--line` border, ⌘K kbd chip.
- **Tabs:** pill tabs; active `#1c2230` bg + ink; badge counts in mono.
- **Tool-call card:** bordered block, rows = icon + verb + mono target + stats + ✓.
- **Approval card:** coral-tinted bg + coral border; shield icon; command in a mono box;
  Approve (ink solid) / Approve for session (outline) / Reject (coral text).
- **Diff:** line-number gutters, `+`/`−` markers, tinted add/del rows, hunk headers.
- **Commit graph:** one lane per repo, coloured dot + line; HEAD/branch chips.
- **Status bar / meta:** mono, `--faint`.

## Bidi chat rules

- RTL paragraphs (`dir="rtl"`, `lang="fa"`) right-aligned, line-height ~1.9, Vazirmatn.
- Inline code / paths / URLs inside RTL text: `dir="ltr"` + `unicode-bidi: isolate`.
- Code blocks and file paths are always LTR regardless of surrounding language.
- Composer supports RTL typing (caret at the logical end); hints stay English.

## Screens

| # | Screen | Reference |
|---|---|---|
| 00 | Dashboard (activity chart, needs-you, live sessions, agents, machines) | [00-dashboard.jpg](screenshots/00-dashboard.jpg) |
| 01 | Chat (streaming, tools, code, approval, inspector; bidi) | [01-chat.jpg](screenshots/01-chat.jpg) |
| 02 | Changes (multi-repo grouped diff + commit) | [02-changes.jpg](screenshots/02-changes.jpg) |
| 03 | Files (repo switcher, tree, preview) | [03-files.jpg](screenshots/03-files.jpg) |
| 04 | Terminal (PTY tabs, ANSI) | [04-terminal.jpg](screenshots/04-terminal.jpg) |
| 05 | Logs (structured events, filters) | [05-logs.jpg](screenshots/05-logs.jpg) |
| 06 | Git (multi-repo history, worktrees, branches, sync) | [06-git.jpg](screenshots/06-git.jpg) |

## Themes and size

Dark is the reference. A light theme overrides the same colour tokens in `style.css`. Theme
(dark, light, system), interface scale and chat text size are set in Settings → Appearance.
