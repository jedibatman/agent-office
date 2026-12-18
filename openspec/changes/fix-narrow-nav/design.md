## Context

The top bar (`header.top` in `web/src/App.vue`, styled in `web/src/app.css`) is one flex row:
- the brand: a 28 px mark and the words "Agent Office";
- the nav: three links, each an 18 px icon and a label, plus the amber Waiting count;
- a "Reconnecting…" status, shown only when the live connection drops.

Nothing in the row wraps or shrinks. Measured on 12/18/2026 at a 375 px viewport, the nav ran from x 139 to x 477. Phone browsers size the layout viewport to the widest content, so the page became 478 px wide and the 375 px page column sat at its left. The page header (`.head-row`) holds the title (`flex: 1`, `overflow-wrap: anywhere`) and Message and Delete on one row, so a title gets what the two buttons leave and breaks mid-word.

`add-comment-popover` added layouts below 56 rem and 40 rem, and its e2e tests run at 375 px, but none of them checks for sideways overflow, so this went unnoticed.

## Goals / Non-Goals

**Goals:**
- No sideways scroll on any view from 320 px up.
- Every nav link still reachable and named, with the Waiting count always visible.
- Page titles wrap between words in narrow windows.
- No visible change where everything already fits.

**Non-Goals:**
- A menu button or drawer.
- Changing the bar's height, colours or order.
- Narrow-window work inside page bodies beyond the header (the bottom sheet already covers comments).

## Decisions

- **D1: icon-only nav links when the labels don't fit (recommended; owner to confirm at plan approval).** Each link hides its label visually (the `sr-only` pattern, so the accessible name stays) and keeps its icon. The Waiting count stays visible because it is the bar's loudest signal (`DESIGN.md`: "Waiting is the loudest thing").
  - Why not wrap the bar onto two lines: it doubles the bar's height on a phone, where height is scarcest, and the underline for the active view no longer lines up with a single row.
  - Why not a menu button: three links don't need hiding behind a tap, and a menu adds a popover, focus handling and tests for no gain.
- **D2: an icon-only link shows its label in a tooltip.** The link is wrapped in the existing `Tip` component (`web/src/icons/Tip.vue`), which shows on pointer rest or keyboard focus, is hidden from assistive technology and repeats the accessible name. The tip always gets the label as its text; the same `@media` rule that shows the labels hides `.nav .tip`, so the breakpoint lives in CSS only and a wide window never shows a tip that repeats a visible label.
- **D3: the breakpoints are measured, not guessed.** Labels hide below the narrowest width at which the full bar fits; the brand's words hide below the narrowest width at which the icon-only bar fits with them. Both are found at implementation by measuring the rendered bar with the Waiting count at three digits and the Reconnecting status shown (D6), rounded up to a whole rem; at and above each, the bar looks as before, though rounding means labels hide a little before they strictly have to. They are recorded here, and they become `@media (width < …)` rules beside the existing `40rem` and `56rem` ones.
- **D4: the page header stacks below 40 rem (recommended; owner to confirm at plan approval).** `.head-row` wraps; the title takes the whole row (`flex-basis: 100%`) and the buttons follow at the right. `overflow-wrap: anywhere` stays, so a single word longer than the column (a long id) still breaks rather than overflow. 40 rem matches the width at which comments switch to tap (`add-comment-popover` D15), so the two narrow layouts change together.
- **D5: the overflow test covers every top-level view, and can't be fooled by clipping.** `top_bar_fits_narrow_windows` checks the page list, a page view, Waiting on You and Settings at 320, 375 and 414 px, with the Reconnecting status shown (`/api/events` aborted with `page.route`, set up before the first navigation, since an open stream isn't cut). On each it asserts:
  - `document.documentElement.scrollWidth <= document.documentElement.clientWidth`, which catches any wide element and doesn't let a scrollbar's width through as `innerWidth` would;
  - every nav link's, the brand's and the status's box lies within `[0, clientWidth]`, so an `overflow: hidden` that clips Settings still fails;
  - the status is visible.
- **D6: on the narrowest windows the Reconnecting status shows as an icon.** Adding up `app.css` widths, the icon-only bar with the brand mark comes to about 287 px, but about 391 px with "Reconnecting…" shown, which a 320 or 375 px window can't hold. So below the brand breakpoint the status shows an icon (a new entry in `web/src/icons/map.ts`), keeps its words visually hidden inside `role="status"` (so screen readers still hear "Reconnecting…"), takes `tabindex="0"` so keyboard users can reach its `Tip`, and the bar's side padding and gaps drop from `xl` to `md` there. The icon is `on-bar`, not amber: `DESIGN.md` keeps amber for work that needs the person, and it would sit beside the Waiting count.

## Risks / Trade-offs

- Icon-only links rely on people knowing the three icons. The tooltip (D2) and the accessible names cover that, and the icons are the ones the wide bar already pairs with their words.
- The overflow test may catch something other than the bar on one of the views (a wide table or code block in a page body). If it does, that is a real bug at that width: fix it in this change if it's small, otherwise narrow the test to that view and record it as a Known Gap.

## Migration Plan

This is styling only. It ships in the next release and reverts cleanly.

## Open Questions

- D1, D4 and D6 are the choices the owner makes at plan approval, each with a mock-up screenshot at 375 px.

## Assumptions

- `Tip` can wrap a router link without changing its focus order or the link's underline and focus ring. Today it wraps buttons and icons (`PageTile.vue`, `LayoutSwitch.vue`), not links, so task 1.3 checks the underline and ring still line up.
- By the arithmetic in D6, the label breakpoint falls near 38 rem and the brand-words breakpoint near 28 rem with the status shown, both below the `40rem` and `56rem` layouts, so the bar and the bottom sheet don't interact. Measurement in task 1.2 sets the real values.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| Plan 1 (12/18/2026, `fcf5e7f`) | Fresh plan reviewer, shared with `add-issue-parity` | 2: the bar can't fit at 320 or 375 px while "Reconnecting…" shows; the overflow test could pass with the bar clipped or a scrollbar's width of overflow | D6 and a new requirement (the status as an icon on the narrowest bar); D5 checks `clientWidth` and each element's box; minors: tip hidden by the label rule (D2), `Tip` assumption corrected, "at and above the measured breakpoints", route set before navigation, mid-word break attributed to the header row |
| Plan 2 (12/18/2026, `3436b00`) | Same reviewer, confirmation pass | None; 5 minors | Status icon `on-bar` not amber, focusable for its tip, a `map.ts` icon; axe at 320 and 375 px with the status shown; label breakpoint near 38 rem. No further material findings. |
