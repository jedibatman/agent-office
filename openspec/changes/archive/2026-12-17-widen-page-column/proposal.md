## Why

Raised by the owner on 12/17/2026 while planning code and diff blocks: the page column stops at 64 rem on every window, so a large screen is mostly empty margin, while code, tables and the page list are the content that needs the room. Code blocks land after this change, so they are designed for the wider column from the start.

## What Changes

- The main column steps up on large windows: 64 rem below 1,440 px (as today), 80 rem from 1,440 px and 100 rem from 1,920 px. Every view that uses the column widens with it, except Settings and the Not Paired screen.
- Text keeps today's width, at most 64 rem: summaries, Markdown text (paragraphs, lists, blockquotes and headings, in reports too), plan sections, question, option and draft cards, notes, replies and messages, text and callout blocks, block inputs, and the boxes you type in.
- Tables, code, result rows, the page list (table and cards) and the Work Status board use the whole column. The card grid goes from three across to four at 80 rem and five at 100 rem.
- Charts in reports stop at 64 rem, since their height is fixed.
- New design tokens: `content-max-wide` (80 rem), `content-max-wider` (100 rem) and `text-max` (64 rem) beside `content-max` (64 rem), in `DESIGN.md` and `web/src/theme.css`.
- Nothing changes in a window narrower than 1,440 px.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: new requirements Page Column Widens on Large Windows, Text Keeps Its Width in a Wide Column, Tables and Code Use the Whole Column, Charts Stop at 64 rem, and Card Grid Widens With the Column; Card Grid's "three across at the full main column" becomes "three across in the 64 rem column".
- `visual-identity`: a new requirement, Layout Tokens, for the column and text widths in `DESIGN.md` and `theme.css`.

## Impact

- `web/src/app.css`, `web/src/report/report.css`, `web/src/theme.css`, `DESIGN.md`.
- Tests: a new `web/e2e/layout.spec.ts`, and `design_md_has_layout_tokens` in `web/src/design/tokens.test.ts`.
- Docs: `DESIGN.md` (Layout, Card Grid and Tiles, Charts), `docs/roadmap.md`. `docs/guide.md` and `docs/architecture/` name no widths and don't change.
- No service, CLI, plugin or schema change.
