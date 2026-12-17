Review tier: T1 (stylesheets and design tokens in the browser UI; no service or storage change).

## 1. Tokens

- [x] 1.1 `DESIGN.md` (spacing) and `web/src/theme.css`: add `content-max-wide` 80rem, `content-max-wider` 100rem and `text-max` 64rem beside `content-max` 64rem (D3). Test first in `web/src/design/tokens.test.ts`: `design_md_has_layout_tokens`; `theme_css_matches_design_md` and `css_uses_only_theme_properties` still pass, and `pnpm --dir web design:lint` reports 0 errors.

## 2. Column Steps

- [x] 2.1 `web/src/app.css`: `.main` takes `content-max-wide` from `width >= 90rem` and `content-max-wider` from `width >= 120rem` (D1, D7); `.settings` and `.not-paired` keep `content-max` (D8). Test first in `web/e2e/layout.spec.ts`: `column_widens_at_large_windows`, `page_list_uses_the_whole_column`, `tables_and_code_use_the_whole_column`; `card_grid_is_three_across_with_aligned_fields` (`web/e2e/grid.spec.ts`) still passes.

## 3. Text Measure

- [x] 3.1 `web/src/app.css`: text-only containers take `max-width: var(--ao-text-max)` whole, and Markdown's top-level elements other than `pre` and `table` do too (D2, D4); the page header's buttons sit at the column's right edge (D5). `web/src/report/report.css`: the report's paragraphs, lists, `dl`, blockquotes and headings take the same limit inside the shadow root (`details` dropped in 8.1). Test first in `web/e2e/layout.spec.ts`: `text_keeps_its_width_in_a_wide_column` (with the header's Delete at the column's right edge); `tables_and_code_use_the_whole_column` still passes, so no table or code took the limit.

## 4. Charts

- [x] 4.1 `web/src/report/report.css`: `.ao-chart` takes `max-width: var(--ao-content-max)` (D6). Test first in `web/e2e/layout.spec.ts`: `charts_stop_at_64rem`; `web/e2e/chart.spec.ts` still passes.

## 5. Laptop Guard

- [x] 5.1 `web/e2e/layout.spec.ts`: `laptop_layout_unchanged` records the widths at 1,280 px (column, summary, cards, message box, plan text and code, report text, table and chart, block text, table and note, decision cards and note boxes, draft cards, text, code and editor, Work Status board, list table). It is a guard, not a failing-first test: with the 8.1 cases added it was run against `origin/main`'s `app.css`, `report.css` and `theme.css` (built and embedded) and passed, and it passes on this branch.

## 6. Docs

- [x] 6.1 `DESIGN.md`: Layout (the steps, the text measure, what is text and what is full width), Card Grid and Tiles (three, four and five across), Charts (at most `content-max`) and the Do's and Don'ts; `pnpm --dir web design:lint` reports 0 errors and `design_md_has_layout_tokens` passes.
- [x] 6.2 `docs/roadmap.md`: a Wider page column row linked to this change, In progress, with the owner's request of 12/17/2026; the code and diff blocks row depends on it; the summary names it. `sh scripts/docs/check-links.sh` passes.

## 7. Acceptance

The intermediate commits were not each green: each group's commit carries tests for later groups that fail until those groups land. Only the branch tip is validated.

- [x] 7.1 `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build`, `cargo build`, `pnpm --dir web e2e` (all of it), `pnpm --dir web design:lint` (0 errors), `sh scripts/docs/check-links.sh`, `cargo fmt --check` and `openspec validate widen-page-column --strict` pass.

## 8. Branch Review Fixes

- [x] 8.1 `web/src/app.css`: decision asks limit their parts but not their Markdown fields (`.ask > :not(.field)`); draft cards limit their parts but not their Markdown text (`.draft > :not(.md)`), so a draft's tables and code use the column; every `.banner` (the page list's Clear Closed result too) is limited. `web/src/report/report.css`: `details` is no longer limited whole. `design.md`: D2 keeps only the owner's rule and D4 holds the implementer's classification. Test first in `web/e2e/layout.spec.ts`: `text_keeps_its_width_in_a_wide_column` gains decisions, draft, Answers and Messages and block note cases (failed on the decision heading before the fix); `tables_and_code_use_the_whole_column` gains draft code and a draft table (failed at 966 px) and a report log in `details` (failed at 1,024 px with `details` limited); the new `status_lines_keep_their_width` (the line was 1,600 px wide in a 1,920 px window before the fix); `laptop_layout_unchanged` gains decisions, draft and block note rows (see 5.1).
- [x] 8.2 `web/src/app.css`: the read-only and problem lines under Submit span the row and take `padding-inline-end: max(0px, calc(100% - var(--ao-text-max)))`, so they stay under the buttons while their text stops at `text-max` (D4); a `max-width` on them had let them sit beside Submit in a wide column (the test saw it at 1,920 px). Test first in `web/e2e/layout.spec.ts`: `status_lines_keep_their_width` checks the read-only line's top is below Submit's bottom, and its text at most `text-max`, at 1,440, 1,600 and 1,920 px (failed at 1,920 px before the fix).
- [x] 8.3 Acceptance again: everything in 7.1 passes.
