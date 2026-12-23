## 1. Top Bar (Review Tier T1)

- [ ] 1.1 In `web/e2e/layout.spec.ts`, add `top_bar_fits_narrow_windows` (D5) for a page view and Settings at 320, 375 and 414 px, with the Reconnecting status shown (`/api/events` aborted with `page.route` before the first navigation), each asserting the D5 checks: `scrollWidth <= clientWidth` on the document, every nav link's, the brand's and the status icon's box within `[0, clientWidth]`, the status icon visible, and the nav's links named All Pages, Waiting on You (n) and Settings. The list views join in 3.1. Add `top_bar_keeps_its_labels_when_they_fit`: at 1,280 px and at 784 px with the status shown, every label, the brand's words and the status's words show on one line. `top_bar_fits_narrow_windows` fails before 1.2; `top_bar_keeps_its_labels_when_they_fit` guards today's look and passes throughout.
- [ ] 1.2 In `web/src/App.vue`, `web/src/app.css` and `web/src/icons/map.ts` (with its name added to `web/src/icons/Icon.test.ts`), build D1, D3 and D6: the status icon below 49 rem, icon-only links below 45 rem, the brand's mark alone with `md` padding and gap below 29 rem, the Waiting count always shown. Measure the bar again and correct D3's table if a number moved. Test: `top_bar_fits_narrow_windows`, `top_bar_keeps_its_labels_when_they_fit`, and two new tests in `web/e2e/layout.spec.ts` that fail before this task: `narrow_top_bar_keeps_the_status` (at 320 px the status's text is "Reconnecting…", focus and pointer rest on its icon each show the tooltip, and the tooltip lies inside the window with no sideways scroll; at 1,280 px Tab never stops on it) and `top_bar_gives_way_in_order` (one pixel either side of 784, 720 and 464 px).
- [ ] 1.3 In `web/src/App.vue`, wrap each nav link in `Tip` with its label as text, and hide `.nav .tip` in the rule that shows the labels (D2). Test: new `icon_only_nav_shows_its_label` in `web/e2e/layout.spec.ts` passes: keyboard focus at 375 px shows the tip; at 1,280 px focus shows none; at both widths the active link's underline and focus ring sit inside the link's box as before.

## 2. Page Header (Review Tier T1)

- [ ] 2.1 In `web/e2e/layout.spec.ts`, add `page_header_stacks_in_narrow_windows` (D4): at 375 px the title spans the column, no word is split across lines (each word's client rects lie on one line), and Message and Delete sit below the title at the column's right edge. At 640 and 1,280 px they sit on the title's row. It fails before 2.2.
- [ ] 2.2 In `web/src/app.css`, wrap `.head-row` below 40 rem, with the title at `flex-basis: 100%` and `sm` space under the row. Test: `page_header_stacks_in_narrow_windows` passes, and so do the existing `web/e2e/layout.spec.ts` tests.

## 3. Page List (Review Tier T1)

- [ ] 3.1 In `web/e2e/layout.spec.ts`, add the page list and Waiting on You, each as List and as Cards, to `top_bar_fits_narrow_windows` (D5), and add `list_rows_stack_in_narrow_windows` (D7): at 320 and 375 px each row's title is at least 8 rem wide and shows "Release Checks" whole, a long title takes two lines and ends in an ellipsis, agent, repo, state and the three buttons sit on the line below without overlap, the table's five column names are still in the accessibility tree, and the loading rows take the same shape; at 768 px and wider a row is one line. Add `narrowest_window_card_footer_fits`: at 320 px a waiting card with an Open button holds its footer inside its padding. All fail before 3.2.
- [ ] 3.2 In `web/src/app.css`, build D7: two-line rows and loading rows below 48 rem with the heading row visually hidden, cards at `min(19rem, 100%)`, and the tighter card footer below 24 rem. Test: the 3.1 tests pass, and so do `web/e2e/list.spec.ts`, `web/e2e/grid.spec.ts` and `web/e2e/finder.spec.ts`. Measure the finder's results at 320 and 375 px for its Known Gaps entry (4.2).

## 4. Accessibility and Docs (Review Tier T1)

- [ ] 4.1 In `web/e2e/a11y.spec.ts`, add `narrow_top_bar_is_accessible`: axe finds nothing on the page list, as List and as Cards, at 375 and 320 px in light and dark, with `/api/events` aborted so the status shows, and the focus ring inside the bar keeps 3:1. Test: it passes.
- [ ] 4.2 Update `DESIGN.md`: Top Bar and Navigation (the three breakpoints, tooltips, the status icon), Icons (`Unplug`), Layout ("Phone layouts are out of scope" becomes the 320 px floor; the header stacks below 40 rem; two-line rows below 48 rem; cards never wider than the column). In `docs/architecture/README.md`, replace the Known Gaps entry for the narrow top bar with one for the finder's results. Move the roadmap row. Test: `sh scripts/docs/check-links.sh` prints no broken link, and `pnpm --dir web design:lint` shows 0 errors.

## 5. Acceptance

- [ ] 5.1 Run and record in `design.md`:
  - `pnpm --dir web typecheck`
  - `pnpm --dir web test`
  - `pnpm --dir web build`, then `cargo build`
  - `pnpm --dir web e2e`
  - `pnpm --dir web design:lint`
  - `sh scripts/docs/check-links.sh`
  - `openspec validate fix-narrow-nav --strict`
