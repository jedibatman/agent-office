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
- **D2: an icon-only link shows its label in a tooltip.** The link is wrapped in the existing `Tip` component (`web/src/icons/Tip.vue`), which shows on pointer rest or keyboard focus, is hidden from assistive technology and repeats the accessible name. Shown on wide windows too, it would only repeat the visible label, so the tip's text is given only while the label is hidden.
- **D3: the breakpoints are measured, not guessed.** Labels hide below the narrowest width at which the full bar fits; the brand's words hide below the narrowest width at which the icon-only bar fits with them. Both are found at implementation by measuring the rendered bar with the Waiting count at three digits and the Reconnecting status shown, rounded up to a whole rem. They are recorded here, and they become `@media (width < …)` rules beside the existing `40rem` and `56rem` ones.
- **D4: the page header stacks below 40 rem (recommended; owner to confirm at plan approval).** `.head-row` wraps; the title takes the whole row (`flex-basis: 100%`) and the buttons follow at the right. `overflow-wrap: anywhere` stays, so a single word longer than the column (a long id) still breaks rather than overflow. 40 rem matches the width at which comments switch to tap (`add-comment-popover` D15), so the two narrow layouts change together.
- **D5: the overflow test covers every top-level view.** `top_bar_fits_narrow_windows` checks the page list, a page view, Waiting on You and Settings at 320, 375 and 414 px, with the Reconnecting status shown (`/api/events` aborted with `page.route`). It checks `scrollWidth <= innerWidth` on the document, which catches any wide element, not just the bar.

## Risks / Trade-offs

- Icon-only links rely on people knowing the three icons. The tooltip (D2) and the accessible names cover that, and the icons are the ones the wide bar already pairs with their words.
- The overflow test may catch something other than the bar on one of the views (a wide table or code block in a page body). If it does, that is a real bug at that width: fix it in this change if it's small, otherwise narrow the test to that view and record it as a Known Gap.

## Migration Plan

This is styling only. It ships in the next release and reverts cleanly.

## Open Questions

- D1 and D4 are the two choices the owner makes at plan approval, each with a mock-up screenshot at 375 px.

## Assumptions

- `Tip` can wrap a router link without changing its focus order; it already wraps buttons and links in `PageTile.vue` and `LayoutSwitch.vue`.
- The breakpoints from D3 fall between 30 and 40 rem, below the `56rem` layout, so the bar and the bottom sheet don't interact.
