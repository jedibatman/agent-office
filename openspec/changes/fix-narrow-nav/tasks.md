## 1. Top Bar (Review Tier T1)

- [ ] 1.1 In `web/e2e/layout.spec.ts`, add `top_bar_fits_narrow_windows` (D5): the page list, a page view, Waiting on You and Settings at 320, 375 and 414 px, with the Reconnecting status shown (`/api/events` aborted with `page.route` before the first navigation), each asserting the D5 checks: `scrollWidth <= clientWidth` on the document, every nav link's, the brand's and the status's box within `[0, clientWidth]`, the status visible, and the nav's links named All Pages, Waiting on You (n) and Settings. Add `top_bar_keeps_its_labels_when_they_fit` at 1,280 px. `top_bar_fits_narrow_windows` fails before 1.2; `top_bar_keeps_its_labels_when_they_fit` guards today's look and passes throughout.
- [ ] 1.2 Measure the breakpoints (D3) and record them in `design.md` D3. In `web/src/App.vue` and `web/src/app.css`, hide nav labels visually below the first breakpoint, and below the second hide the brand's words, show the Reconnecting status as a new `web/src/icons/map.ts` icon in `on-bar`, focusable, with its words visually hidden inside `role="status"` and a `Tip`, and drop the bar's padding and gaps to `md` (D6), keeping the Waiting count. Test: `top_bar_fits_narrow_windows`, `top_bar_keeps_its_labels_when_they_fit` and new `narrow_top_bar_keeps_the_status` (in `web/e2e/layout.spec.ts`; fails before this task) pass.
- [ ] 1.3 In `web/src/App.vue`, wrap each nav link in `Tip` with its label as text, and hide `.nav .tip` in the rule that shows the labels (D2). Test: new `icon_only_nav_shows_its_label` in `web/e2e/layout.spec.ts` passes: keyboard focus at 375 px shows the tip; at 1,280 px focus shows none; at both widths the active link's underline and focus ring sit inside the link's box as before.

## 2. Page Header (Review Tier T1)

- [ ] 2.1 In `web/e2e/layout.spec.ts`, add `page_header_stacks_in_narrow_windows` (D4): at 375 px the title spans the column, no word is split across lines (each word's client rects lie on one line), and Message and Delete sit below the title. At 1,280 px the header is unchanged. It fails before 2.2.
- [ ] 2.2 In `web/src/app.css`, wrap `.head-row` below 40 rem, with the title at `flex-basis: 100%`. Test: `page_header_stacks_in_narrow_windows` passes, and so do the existing `web/e2e/layout.spec.ts` tests.

## 3. Accessibility and Docs (Review Tier T1)

- [ ] 3.1 In `web/e2e/a11y.spec.ts`, add `narrow_top_bar_is_accessible`: axe finds nothing on the page list at 375 and 320 px in light and dark, with `/api/events` aborted so the status shows, and the focus ring inside the bar keeps 3:1. Test: it passes.
- [ ] 3.2 Update `DESIGN.md` (Top bar: icon-only below the breakpoint, tooltips, the status icon and `md` padding on the narrowest bar; Icons: the status icon; Layout: the header stacks below 40 rem), remove the Known Gaps entry for the narrow top bar from `docs/architecture/README.md`, and move the roadmap row. Test: `sh scripts/docs/check-links.sh` prints no broken link, and `pnpm --dir web design:lint` shows 0 errors.

## 4. Acceptance

- [ ] 4.1 Run and record in `design.md`:
  - `pnpm --dir web typecheck`
  - `pnpm --dir web test`
  - `pnpm --dir web build`, then `cargo build`
  - `pnpm --dir web e2e`
  - `pnpm --dir web design:lint`
  - `sh scripts/docs/check-links.sh`
  - `openspec validate fix-narrow-nav --strict`
