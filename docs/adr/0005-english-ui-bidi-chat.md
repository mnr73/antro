# ADR 0005 — English-only UI; bidi-correct chat content

- **Status:** accepted
- **Date:** 2026-12-30

## Context
The user does not want a localized (Persian RTL) version of the application UI. However, chat
*content* will frequently be Persian or mixed Persian/English, and must not break when the user
types or the agent replies in Persian.

## Decision
- The **application UI is English-only** (LTR). No RTL layout for chrome.
- The **chat renderer is bidi-aware**: RTL paragraphs (fa/ar) render right-aligned with correct
  shaping; inline code, file paths and URLs inside RTL text are isolated LTR
  (`dir="ltr"` + `unicode-bidi: isolate`); code blocks are always LTR.
- Persian/Arabic chat text uses **Vazirmatn** with larger line-height; the UI keeps Geist.
- The composer supports RTL typing (caret at the logical end); hints/labels stay English.

## Consequences
- One UI to build and maintain; no full i18n/RTL chrome work.
- Chat correctness is a dedicated, tested renderer concern (mixed-direction fixtures).
- Reference: the Orbit Chat screen shows a Persian user bubble, a Persian agent reply with an
  isolated LTR code chip, and RTL typing in the composer.

## Amendment (2026-12-30)
`dir="auto"` decides from the first letter only, which broke Persian sentences that open with an
English term. Chat blocks and the composer now take their direction from the share of RTL letters
(code excluded).
