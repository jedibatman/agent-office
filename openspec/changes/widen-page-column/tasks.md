Review tier: T1 (stylesheets and design tokens in the browser UI; no service or storage change).

## 1. Tokens

- [x] 1.1 `DESIGN.md` (spacing) and `web/src/theme.css`: add `content-max-wide` 80rem, `content-max-wider` 100rem and `text-max` 64rem beside `content-max` 64rem (D3). Test first in `web/src/design/tokens.test.ts`: `design_md_has_layout_tokens`; `theme_css_matches_design_md` and `css_uses_only_theme_properties` still pass, and `pnpm --dir web design:lint` reports 0 errors.

## 2. Column Steps

- [x] 2.1 `web/src/app.css`: `.main` takes `content-max-wide` from `width >= 90rem` and `content-max-wider` from `width >= 120rem` (D1, D7); `.settings` and `.not-paired` keep `content-max` (D8). Test first in `web/e2e/layout.spec.ts`: `column_widens_at_large_windows`, `page_list_uses_the_whole_column`, `tables_and_code_use_the_whole_column`; `card_grid_is_three_across_with_aligned_fields` (`web/e2e/grid.spec.ts`) still passes.

## 3. Text Measure

- [x] 3.1 `web/src/app.css`: text-only containers take `max-width: var(--ao-text-max)` whole, and Markdown's top-level elements other than `pre` and `table` do too (D2, D4); the page header's buttons sit at the column's right edge (D5). `web/src/report/report.css`: the report's paragraphs, lists, `dl`, blockquotes, `details` and headings take the same limit inside the shadow root. Test first in `web/e2e/layout.spec.ts`: `text_keeps_its_width_in_a_wide_column` (with the header's Delete at the column's right edge); `tables_and_code_use_the_whole_column` still passes, so no table or code took the limit.

## 4. Charts

- [x] 4.1 `web/src/report/report.css`: `.ao-chart` takes `max-width: var(--ao-content-max)` (D6). Test first in `web/e2e/layout.spec.ts`: `charts_stop_at_64rem`; `web/e2e/chart.spec.ts` still passes.

## 5. Laptop Guard

- [x] 5.1 `web/e2e/layout.spec.ts`: `laptop_layout_unchanged` records today's widths at 1,280 px (column, summary, cards, message box, plan text and code, report text, table and chart, block text and table, Work Status board, list table). Written and passing before any change, as a guard rather than a failing-first test, and still passing after groups 2 to 4.

## 6. Docs

- [x] 6.1 `DESIGN.md`: Layout (the steps, the text measure, what is text and what is full width), Card Grid and Tiles (three, four and five across), Charts (at most `content-max`) and the Do's and Don'ts; `pnpm --dir web design:lint` reports 0 errors and `design_md_has_layout_tokens` passes.
- [x] 6.2 `docs/roadmap.md`: a Wider page column row linked to this change, In progress, with the owner's request of 12/17/2026; the code and diff blocks row depends on it; the summary names it. `sh scripts/docs/check-links.sh` passes.

## 7. Acceptance

- [x] 7.1 `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build`, `cargo build`, `pnpm --dir web e2e` (all of it), `pnpm --dir web design:lint` (0 errors), `sh scripts/docs/check-links.sh`, `cargo fmt --check` and `openspec validate widen-page-column --strict` pass.
