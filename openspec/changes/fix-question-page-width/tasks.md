Decisions D1–D4 are in `design.md`. Review tier: T1, one fresh reviewer over the branch (styling, no service, schema or security change).

## 1. Tests First

- [x] 1.1 In `web/e2e/layout.spec.ts`, add `boxes_span_the_column`. Across options, plan, report, block, decisions and draft pages at 1,440, 1,600 and 1,920 px, every box named in the Boxes Span the Column requirement fills its parent box within 1 px. It fails on `main`.
- [x] 1.2 Change `text_keeps_its_width_in_a_wide_column` to measure text, not boxes:
  - **Before:** question card, option card, note box, message box, Answers and Messages, decision note box, draft editor and draft tools.
  - **After:** the text inside them (question title, option name and summary, the text box of each `textarea` measured by its content width, answer text, draft heading).
  - Keep the 64 rem cap and the never-narrower check.
- [x] 1.3 Add `edit_text_sits_on_the_title_row`: the draft's Edit Text button is vertically within its title row and its right edge is at the card's content edge within 1 px, at 1,280 and 1,920 px. It fails on `main`.
- [x] 1.4 Add `markdown_rule_spans_its_box`: a `---` in a draft at 1,920 px is as wide as its Markdown box, within 1 px, and starts at its left edge. It fails on `main`.

## 2. Build

- [x] 2.1 `web/src/app.css`: take the box selectors out of the Text measure list and limit the text inside them instead (D1, D4). Add `hr` to the skipped elements with `margin-inline: 0` (D3). Update the block's comment to describe the new rule.
- [x] 2.2 `web/src/pages/Draft.vue` and `app.css`: put Edit Text on a title row with the draft's name, at the card's right edge, and remove the separate toggle row (D2).
- [x] 2.3 `web/src/report/report.css`: give the comment bar, form and outbox the same treatment if they are styled there. They are styled in `app.css`, so 2.1 covers them and `report.css` is unchanged.
- [x] 2.4 `laptop_layout_unchanged` passes unchanged: nothing moves at 1,280 px except Edit Text (D2), which that test does not measure. If it does measure it, update the test and say so.

## 3. Docs

- [ ] 3.1 `DESIGN.md` Layout: boxes span the column, and text inside them stops at `text-max`.
- [ ] 3.2 `docs/roadmap.md`: add this change as in progress; on archive, move it to Done.

## 4. Acceptance

- [ ] 4.1 `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `sh scripts/docs/check-links.sh` and `openspec validate fix-question-page-width --strict` all pass. Record the counts in `design.md`.
