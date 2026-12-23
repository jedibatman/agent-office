## Context

The top bar (`header.top` in `web/src/App.vue`, styled in `web/src/app.css`) is one flex row:
- the brand: a 28 px mark and the words "Agent Office";
- the nav: three links, each an 18 px icon and a label, plus the amber Waiting count;
- a "Reconnecting…" status, shown only when the live connection drops.

The row doesn't wrap, and its parts shrink only until their words wrap. Measured on 12/18/2026 at a 375 px viewport, the nav ran from x 139 to x 477. Phone browsers size the layout viewport to the widest content, so the page became 478 px wide and the 375 px page column sat at its left. The page header (`.head-row`) holds the title (`flex: 1`, `overflow-wrap: anywhere`) and Message and Delete on one row, so a title gets what the two buttons leave and breaks mid-word.

`add-comment-popover` added layouts below 56 rem and 40 rem, and its e2e tests run at 375 px, but none of them checks for sideways overflow, so this went unnoticed.

**Checked against `main` on 12/23/2026** (`823cfde`), with a throwaway prototype in Chromium:
- `App.vue` and the bar's styles haven't changed. `add-open-in-claude` and `add-option-mockups` changed the made-by line, list rows, cards and page bodies.
- With the bar hidden, Settings and every page type (options, plan, decisions, draft, checks, work, report, blocks, and options with a mock-up) fit at 320, 375 and 414 px.
- The page list and Waiting on You don't: the page is 589 px wide, with its titles squeezed to nothing, and at 320 px a card is 32 px too wide. The plan's own goal needs D7.
- The first plan's breakpoints came from adding up `app.css` widths. Measured, the full bar with a three-digit count and the status needs 768 px, not about 608 (D3).

## Goals / Non-Goals

**Goals:**
- No sideways scroll on any view from 320 px up.
- Every nav link still reachable and named, with the Waiting count always visible.
- Page titles wrap between words in narrow windows, and can be read in the page list.
- No visible change where everything already fits.

**Non-Goals:**
- A menu button or drawer.
- Changing the bar's height, colours or order.
- Narrow-window work inside page bodies beyond the header (the bottom sheet already covers comments).
- The finder's results, whose title column is squeezed at phone widths inside a dialog of its own. It goes on the Known Gaps list, with what task 3.2 measures.

## Decisions

- **D1: icon-only nav links when the labels don't fit (owner, 12/23/2026).** Each link hides its label visually (the `sr-only` pattern, so the accessible name stays) and keeps its icon. The Waiting count stays visible because it is the bar's loudest signal (`DESIGN.md`: "Waiting is the loudest thing").
  - Why not wrap the bar onto two lines: it doubles the bar's height on a phone, where height is scarcest, and the underline for the active view no longer lines up with a single row.
  - Why not a menu button: three links don't need hiding behind a tap, and a menu adds a popover, focus handling and tests for no gain.
- **D2: an icon-only link shows its label in a tooltip.** The link is wrapped in the existing `Tip` component (`web/src/icons/Tip.vue`), which shows on pointer rest or keyboard focus, is hidden from assistive technology and repeats the accessible name. The tip always gets the label as its text; the same `@media` rule that shows the labels hides `.nav .tip` (`display: none`), so the breakpoint lives in CSS only and a wide window never shows a tip that repeats a visible label.
- **D3: three measured breakpoints, and the status goes first.** Measured on 12/23/2026 with a three-digit Waiting count and the Reconnecting status shown, then rounded up to a whole rem. The needs below are the built bar's (task 1.2), each about 8 px under the prototype's 768, 709 and 455 px, which set the breakpoints. The breakpoints stay as approved:

  | Below | What Changes | Needs, Without the Change |
  |---|---|---|
  | 49 rem (784 px) | The status shows as an icon (D6) | 761 px |
  | 45 rem (720 px) | The nav's labels hide (D1) | 701 px |
  | 29 rem (464 px) | The brand's words hide; the bar's side padding and gap drop from `xl` to `md` | 447 px |

  At 320 px the narrowest bar needs about 295 px. The status is rare, so it gives way before the labels: a window half as wide as a 1,440 px screen (720 px) keeps its labels. They are `@media (width < …)` rules in `app.css`, measured at the browser's usual 16 px text size. The bar's text is sized in px, so with a smaller text size set in the browser the labels can wrap just above a breakpoint, and with a much larger one cards can still scroll sideways in windows up to about 410 px; both are accepted.
- **D4: the page header stacks below 40 rem (owner, 12/23/2026).** `.head-row` wraps; the title takes the whole row (`flex-basis: 100%`, no right margin) and the buttons follow at the right, with `sm` space under them. `overflow-wrap: anywhere` stays, so a single word longer than the column (a long id) still breaks rather than overflow. 40 rem matches the width at which comments switch to tap (`add-comment-popover` D15), so the two narrow layouts change together. The header's unattended mark wraps its "(off in Settings)" link, which was 13 px too wide at 320 px.
- **D5: the overflow test covers every top-level view, and can't be fooled by clipping.** `top_bar_fits_narrow_windows` checks the page list and Waiting on You (each as List and as Cards), a page view and Settings at 320, 375 and 414 px, with rows and cards that have an Open button and a long title, with the Reconnecting status shown (`/api/events` aborted with `page.route`, set up before the first navigation, since an open stream isn't cut). On each it asserts:
  - `document.documentElement.scrollWidth <= document.documentElement.clientWidth`, which catches any wide element and doesn't let a scrollbar's width through as `innerWidth` would;
  - every nav link's, the brand's and the status's box lies within `[0, clientWidth]`, so an `overflow: hidden` that clips Settings still fails;
  - the status icon is visible.

  `narrow_top_bar_keeps_the_status` runs the first two again with the status's tooltip open. `list_rows_stack_in_narrow_windows` covers what a width check can't: that titles can be read.
- **D6: the Reconnecting status shows as an icon below 49 rem (owner, 12/23/2026).** Its words alone are 94 px, more than a 320 px bar has left.
  - The words stay in the `role="status"` element, visually hidden, so screen readers get them as they do today.
  - Beside that element, not inside it, a `Tip` wraps the icon: a `span` with `role="img"`, the name "Reconnecting…", `tabindex="0"` and `sm` padding around the 18 px icon, so the bar's inside focus ring clears it. At 49 rem and wider this part is `display: none`, so a wide window gets no extra tab stop and no tooltip. When the connection returns the icon goes, and focus on it falls back to the page; that is accepted, since nothing can be done from it.
  - The tooltip lines up with the icon's right edge instead of its centre. Centred, it would run past the window and bring the sideways scroll back.
  - The icon is Lucide's `Unplug`, named `reconnecting` in `web/src/icons/map.ts`, in `on-bar`, not amber: `DESIGN.md` keeps amber for work that needs the person, and it would sit beside the Waiting count.
  - Why not a strip under the bar with the words: it pushes the page down and up again each time the connection drops and returns.
- **D7: below 48 rem a page list row stacks (owner, 12/23/2026).** It is CSS only, so the row's cells, reading order and tab order stay as they are:

  ```css
  grid-template-columns: 1.5rem minmax(0, 1fr) 2rem 2rem 2rem;
  grid-template-areas:
    'type  page  page age   age'
    'type  page  page state state'
    'agent owner open pin   delete';
  column-gap: var(--ao-spacing-sm);
  ```

  - Nothing is dropped. The title takes up to two lines, then an ellipsis, as on a card. The type icon, the title's first line and the age start the row level. Measured at 320 px, the title gets 138 px and the repo 98 px ("agent-office" needs 75).
  - The state pill (75 px) ends at the row's right edge and may run 3 px into the gap before it.
  - A failed Pin or Open ("Not opened (open_failed)") takes its own line under the title, wrapping, instead of squeezing it.
  - The heading row is visually hidden, not removed, so the table keeps its column names for screen readers. `.skeleton-row` takes the same columns, at the height of a row with a one-line title and no pill.
  - The type and agent tooltips, in rows and on cards, start at their cell's left edge below 48 rem. Centred, "Running unattended" would start 18 px off the screen.
  - 48 rem (768 px) rather than 40: the fixed columns leave the title about 146 px at 768 px and under 20 px at 640.
  - The card grid's smallest column becomes `min(19rem, 100%)`. Below 23 rem, where a card can be narrower than 19 rem (22 rem, and a rem for a scrollbar that takes space), its footer's state column is 4.75 rem and its gaps `xs`, so three buttons fit the 17 rem card of a 320 px window and every field keeps its place from card to card. Beside a 15 px scrollbar, a window under 333 px lets the buttons run up to 13 px into the card's padding, never past its edge; accepted.
  - Why not always show cards on a phone: a card is about five rows tall, so a phone would show one page at a time, and the Layout switch would have to lie or hide.
  - Why not leave the list for later: it is the first screen, and its titles can't be read at all on a phone.

## Risks / Trade-offs

- Icon-only links rely on people knowing the three icons. The tooltip (D2) and the accessible names cover that, and the icons are the ones the wide bar already pairs with their words.
- `show whether a page's session is listening` (roadmap, planned in another session) will add to list rows and the page header. Whichever lands second fits its field into the stacked row.
- The overflow test may catch something other than the bar on one of the views (a wide table or code block in a page body). If it does, that is a real bug at that width: fix it in this change if it's small, otherwise narrow the test to that view and record it as a Known Gap.

## Migration Plan

This is styling only. It ships in the next release and reverts cleanly.

## Open Questions

None. The owner approved the plan on 12/23/2026 and picked D1, D4, D6 and D7 as recommended, from a mock-up of every option at 375 px (D6 at 320 px, D7 at both).

## Assumptions

- `Tip` can wrap a router link without changing its focus order or the link's underline and focus ring. Today it wraps buttons and icons (`PageTile.vue`, `LayoutSwitch.vue`), not links, so task 1.3 checks the underline and ring still line up.
- The breakpoints hold for macOS's system font, the one the UI uses on the owner's Mac. They leave 17 to 23 px to spare for another font.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| Plan 1 (12/18/2026, `fcf5e7f`) | Fresh plan reviewer, shared with `add-issue-parity` | 2: the bar can't fit at 320 or 375 px while "Reconnecting…" shows; the overflow test could pass with the bar clipped or a scrollbar's width of overflow | D6 and a new requirement (the status as an icon on the narrowest bar); D5 checks `clientWidth` and each element's box; minors: tip hidden by the label rule (D2), `Tip` assumption corrected, "at and above the measured breakpoints", route set before navigation, mid-word break attributed to the header row |
| Plan 2 (12/18/2026, `3436b00`) | Same reviewer, confirmation pass | None; 5 minors | Status icon `on-bar` not amber, focusable for its tip, a `map.ts` icon; axe at 320 and 375 px with the status shown; label breakpoint near 38 rem. No further material findings. |
| Plan 3 (12/23/2026, `ad2531a`) | Fresh plan reviewer, after the check against `main`: D3 re-measured with the status giving way first; D6's markup, tooltip edge and tab stop; D7 added; `Icon.test.ts` added to the work | 4: at 320 px the repo is cut to nothing; a failed Pin or Open hides the title; row tooltips run off the left edge; the tighter card footer moves its fields from card to card | D7 reshaped (state under age, agent and repo beside the buttons) and re-measured; the problem's own line; left-aligned tooltips; a fixed 4.75 rem state column below 22 rem; minors: tests at every breakpoint with a three-digit count, the header title's margin, focus and announcement wording, the axe scenario, more of `DESIGN.md` |
| Plan 4 (12/23/2026, `af57bc9`) | Same reviewer, confirmation pass | None; 1 minor | The loading row's height named. No further material findings. |
| Groups 1 to 3 (12/23/2026) | One reviewer, each group in its own scratch worktree | 1, in group 2: a page that asked for unattended reopen was 333 px wide at 320 px | The mark wraps, with that page in the overflow test. No further material findings on any group. |
| Branch (12/23/2026, `08d4251e`, tier T1) | Fresh branch reviewer, then a confirmation pass at `9acf93b6` | None; 5 minors, then 2 on wording | The card footer tightens from 23 rem; the search box shrinks with large text; the 16 px text size stated (D3); Loading States changed; the mark added to the proposal and D4. No further material findings. |

## Validation Results

Run on 12/23/2026 on the branch with `main` at `89dd7dd9` merged in:

| Command | Result |
|---|---|
| `pnpm --dir web typecheck` | Clean |
| `pnpm --dir web test` | 463 passed |
| `pnpm --dir web build`, then `cargo build` | Built |
| `pnpm --dir web e2e`, in three shards | 393 passed |
| `pnpm --dir web design:lint` | 0 errors, 16 warnings, all there before |
| `sh scripts/docs/check-links.sh` | No broken links |
| `openspec validate fix-narrow-nav --strict`, then `--all --strict` once archived | Valid |
| `cargo test --workspace` | 956 passed |

Three tests outside this change failed once each in earlier full runs, two of them only with four shards running at once:

- `delete_page_from_header_with_confirm` fails as often on `main` under the same load (10 runs in 120, against 9 in 120 on this branch).
- `set_aside_resend_survives_another_tab` fails as often on `main` (1 run in 120, on each).
- `comment_across_chart_leaves_chart_unhighlighted`, which compares two screenshots exactly, then passed 120 repeats.
