## Why

On 12/17/2026, two changes earlier, the page column widened on large windows (`widen-page-column`). Pages then showed a ragged mix of widths. Question cards, notes and the message box stopped at 64 rem. Draft cards and decision asks spanned the wider column, but their headings, buttons and editors stopped at 64 rem inside them.

The owner reported a draft page from another session that looked wrong:
- The question card was narrower than the draft card below it.
- Edit Text floated mid-card with no gap to the text box under it.
- The line under the draft's Fields sat off-centre.

Shown real screenshots of two layouts, the owner chose that every box spans the column.

## What Changes

- **Every box spans the column.** Question and option cards, notes, the plan's verdict, Answers and Messages, the message box, the report's comment bar, form and outbox, callouts, block inputs, banners, draft cards and decision asks all span it, with their headings, controls and editors.
- **Text inside a box keeps the 64 rem measure.** This covers paragraphs, headings, option names and summaries, and the text you type, which wraps at 64 rem inside a wider box.
- **Edit Text moves.** It now sits on the draft's title row, at the card's right edge.
- **A Markdown rule (`---`) spans its box.** It is no longer pushed to the right.
- **Nothing changes in a window narrower than 1,440 px,** except Edit Text's move (D2).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: Text Keeps Its Width in a Wide Column now limits only text, not the boxes it sits in. Boxes Span the Column is a new requirement.

## Impact

- **Code:** `web/src/app.css`, `web/src/pages/Draft.vue`; `web/src/report/report.css` only if the comment form lives there.
- **Tests:** `web/e2e/layout.spec.ts`.
- **Docs:** `DESIGN.md` Layout, and `docs/roadmap.md`.
- No service, CLI, plugin or schema change.
