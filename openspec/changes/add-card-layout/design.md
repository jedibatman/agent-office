# Design: Add Card Layout

## Context

See `proposal.md` for why. Sources: `DESIGN.md` (Blueprint), the archived change `openspec/changes/archive/2026-12-05-add-visual-identity/` (D7–D11 and its As-built notes: the page store, the batch route, the preview components, the held list), the main specs in `openspec/specs/browser-ui/` and `openspec/specs/visual-identity/`, the UI under `web/src/`, and the owner's answers on the decisions page (D1). The clean-room rule holds: `docs/reference/it-ux.md` says It shows its pages as a grid of preview cards; nothing else here comes from It.

**Shape of the change.** Browser only. The held list learns a second way to draw its sections (a grid of tiles beside today's table) and a switch that lets the pointer stop holding it; a tile reuses the preview component at a smaller size; a composable watches many previews at once; a small observer decides which tiles draw their preview. No route, event or schema changes.

**Names.** The popover that opens over a row stays the **page card** (`PageCard.vue`). A grid cell is a **tile** in code (`PageTile.vue`, `.page-tile`) so the two never share a name; the UI and `DESIGN.md` call the layout **Cards**.

## Goals / Non-Goals

**Goals:**
- Switch the list between the table and a card grid from the toolbar; remember it in this browser.
- See many pages' content at once, every card's data live, at a cost that follows the screen.
- Keep every row's field and action on the card, with the same names, so nothing is lost by switching.
- Keep the hard rule: nothing an agent does changes the route, moves focus (beyond putting back focus a change dropped), scrolls the view, or opens a dialog, finder or card.

**Non-Goals:**
- Changing the table layout, the page card over rows, or the finder.
- A service-side layout setting (owner chose the browser, D1).
- Drag to reorder, card sizes you can pick, or phone layouts.
- Changing what the store reads or how the batch route answers.

## Decisions

### D1. Owner Choices (12/5/2026)

Asked on the decisions page `add-card-layout-decisions` (version v2, with a sketch per option), answered 12/5/2026:

| Question | Pick | Owner's note |
|---|---|---|
| Where the switch lives | Toolbar toggle | |
| How the choice is remembered | In this browser | |
| Card size and density | Three across | |
| Holding still in a grid | Hold only on focus | "ideally, this is animated with a snappy animation of some kind rather than teleporting / jumping" |
| Hover detail card in the grid | None; details on the card | |
| How many previews load | Cards on screen plus one screen ahead | "the cache should be replaced with realtime, where there is a sliding window that needs to be rendered but all the underlying data is live / realtime" |

The two notes refine the picks. D5 and D7 hold this design's reading of them. The plan page asks five questions before implementation: Q1 the move animation (D5), Q2 the click guard (D5), Q3 the reading of "live" (D7), Q4 whether Waiting on You gets its own switch (D2), and Q5 whether a mouse click's focus holds the grid (D4).

**Plan approval (12/5/2026).** The owner approved the plan on the page `add-card-layout-plan` (version v1) with every recommended pick: Q1 slide and fade, 200 ms (D5); Q2 clicks ignored for 300 ms after a move (D5); Q3 every grid page live, the store's rules otherwise unchanged (D7); Q4 the same switch in a slim toolbar on Waiting on You (D2); Q5 only keyboard focus holds the grid, an open confirm dialog too (D4). Approval covers implementing the change and archiving it on the branch once review is clean.

**Reverses an earlier rule for the grid only.** `DESIGN.md` says "Nothing moves or flashes on its own" and "Motion … never draws attention to what an agent did", and the table holds still under the pointer. In the card layout the owner chose that the grid stays current under a still pointer, with its changes animated. The table keeps today's rule. `DESIGN.md` records the exception (group 1).

### D2. Layout Switch

- `web/src/list/LayoutSwitch.vue`: a `role="group"` named "Layout" with two icon buttons, "List" and "Cards", each with `aria-pressed`, a 16 px icon (`layoutList` → Lucide `List`, `layoutCards` → Lucide `LayoutGrid`) and a `Tip` repeating its name. Pressing the pressed one does nothing.
- **Placement (Q4):** the right end of `ListToolbar.vue` (after Clear Closed Pages), and the right end of a toolbar row of its own at the top of `Waiting.vue`, which has no toolbar today.
- **Persistence:** `web/src/list/layout.ts` holds one module-level `layout: Ref<'list' | 'cards'>`, read once at app start from `localStorage['ao-layout']` (anything other than `cards` reads as `list`, so the first visit is the table) and written on every change. Both views share it. Another open tab picks a change up on its next load, not live: no tab's screen changes without its own input. A storage error (private mode, quota) keeps the in-memory choice and is otherwise ignored.
- Switching keeps the query (`q`, `show`, `sort`), focus stays on the pressed button, and the view does not scroll.

### D3. Grid and Tile

- **Grid:** each section's tiles are a list (`<ul role="list">`, one `<li>` per tile) laid out as `grid-template-columns: repeat(auto-fill, minmax(19rem, 1fr))` with a 16 px (`lg`) gap. At the 64 rem main column that is three across, each about 20.7 rem; a narrower window gives two or one. Section headings (Waiting on You, All Pages) and the held line stay as in the table.
- **Tile** (`web/src/list/PageTile.vue`), top to bottom:
  - **Preview frame:** the full tile width, 12 rem tall, `stripe` ground, clipped, with the bottom fade the page card's frame has. Inside, `PagePreview` at its `tile` size (D7).
  - **Title:** the title link in `row-title`, at most two lines then an ellipsis, whole in its accessible name. The link's `::after` stretches over the preview and title, so a click there opens the page; the lines below sit above it.
  - **Undelivered line:** "<n> answers not yet delivered" ("answer" for 1), from `held + claimed`, in `body-sm` `waiting`, only when the count is above 0. Its height is always kept, so tiles in a row stay the same height.
  - **Meta line:** repo (the rest of the width, muted, ellipsis) and age (4.5 rem, tabular, right-aligned), 8 px apart.
  - **Footer:** a grid `1.5rem 5.75rem 1.75rem 1fr 2rem 2rem` with 8 px gaps: type icon (named "<Type> page", tooltip), state pill (Waiting or Closed or nothing), agent dot (named and with tooltip as in the row), a spacer, the Pin toggle and the Delete icon button (always visible, named "Pin <title>" and "Delete <title>"). **Fit check** at the narrowest tile (19 rem, 17.5 rem inside 12 px padding): fixed cells 13 rem plus five 0.5 rem gaps is 15.5 rem, leaving the spacer 2 rem; the meta line leaves the repo at least 12.5 rem.
  - **Look:** `surface`, `lg` radius, 1 px `line` edge, Elevation 1, `md` padding around the body; a waiting tile has the 3 px `waiting` left edge; the pointer over a tile turns its edge `control`. A tile whose page is gone greys as a gone row does.
- **Keyboard:** Tab goes title, Pin, Delete in each tile, tile after tile in reading order. No arrow-key grid navigation. Focus rings as everywhere.
- **No page card in the grid.** Tiles don't use `useRowCard`: resting, focusing or clicking never opens a popover. The finder keeps its preview pane.
- **Skeleton:** until the first listing, the Cards layout shows six skeleton tiles (frame, title, meta and footer blocks) and the visually hidden "Loading pages" status (`TileSkeleton.vue`), in place of the table's six rows.
- Pin, Delete (with `RowDelete`'s modal confirm), acts and focus after a successful delete (the view's `h1`) work as from a row; `PageTile` emits the same `delete` and `acted` events as `PageRow`.

### D4. Held List in Two Layouts

- `HeldList.vue` takes `layout: 'list' | 'cards'` and draws each section as today's table or as D3's grid; sections, the held line, Show Now, acts, `RowDelete` and the focus-restore logic are shared. `data-row` and `data-role` stay on each tile and its controls, so a release puts focus back on the same control of the same tile.
- It also takes `holdOnPointer: boolean` (true for the list, false for cards). With it false, pointer enter and leave neither hold nor release, and `holding` is `keyboardFocusIn || dialogOpenIn || cardOpenIn(…)`:
  - **`keyboardFocusIn` (Q5, this plan's reading of "hold only on focus"):** focus is inside the grid and the focused element matched `:focus-visible` when it got focus. A mouse click on a tile's Pin focuses it in Chromium without `:focus-visible`, so it doesn't freeze the grid; Tab does. Safari, which doesn't focus buttons on click, behaves the same.
  - **`dialogOpenIn`:** a confirm dialog opened from the grid (row Delete) is open; nothing moves behind a confirm, however it was opened.
  - `cardOpenIn` stays for the list; no card opens in the grid.
- The list layout keeps today's rule exactly (`holdOnPointer: true`, any focus holds); every table hold test passes unchanged.

### D5. The Grid Follows Changes, Animated (Owner Note 1)

- **When the grid applies a listing:** at once while the grid isn't held (D4), whatever the pointer does. While held it behaves as the table does: tiles stay, a gone tile greys in place, "n changes waiting" with Show Now; released by keyboard focus leaving, the dialog closing, Show Now, or the first listing that shows a pin or delete made from it. Focus after a release follows today's rule: the same control of the same tile when that page is still shown, else the list. A release while the grid isn't held leaves focus alone, with one repair: when focus is inside the grid without holding it (after a mouse click), `HeldList` records its row and role before applying, as `release()` does, and if the update lost focus (a moved node's re-insert, or a leaving tile turning inert, drops it to the body) puts it back quietly (`focusQuietly`) on the same control, or on the grid when that tile left. Focus put back after a mouse action isn't `:focus-visible`, so the grid stays unheld.
- **Animation (this design's reading of the note; Q1):** each section's `<ul>` is a `TransitionGroup`, kept mounted while the section shows (the section's empty message is drawn beside it, once the last leave ends). Tiles that change place slide there (FLIP via `move-class`) over `--ao-motion-move` (200 ms, `cubic-bezier(0.2, 0, 0, 1)`: fast start, soft landing); new tiles fade and scale in from 96% over `--ao-motion-fast`; removed tiles fade out over `--ao-motion-fast`, held at their last box (absolutely placed in their section, which is `position: relative`, through the CSSOM in `onBeforeLeave`) so their neighbours slide into the gap.
- **Sections slide too.** When the Waiting on You section appears (the first waiting page) or goes (the last one answered), the section fades in or out over `--ao-motion-fast` and the All Pages section below slides to its new place over `--ao-motion-move` (the sections' own `TransitionGroup` move class, so one animation, no hand-written FLIP), so it doesn't jump by the section's height. In Cards only, the sections are wrapped in that `TransitionGroup`; a leaving section is taken out of flow at its last box in its `onBeforeLeave`, as tiles are, so the move is seen. The List layout draws its sections exactly as today.
- **A leaving tile is out of reach.** `onBeforeLeave` sets `inert` on the leaving `<li>` and removes its `data-row`, so a release's focus restore can't land on it and nothing in it takes a click.
- **Reduced motion:** the existing `prefers-reduced-motion` block in `app.css` (every element, `!important`) already zeroes these transitions and animations; tiles and sections appear, move and vanish at once. No hand-written animation runs, so nothing else needs the media query.
- **Click guard (Q2):** after a release, `HeldList` compares each tile's index in its section (and the section's top) before and after, and marks every tile that moved or arrived with `movedUntil = now + move duration (0 under reduced motion) + TILE_CLICK_GUARD_MS` (300 ms). A capture-phase `click` listener on the tile (as `PageRow`'s `blockIfGone`) calls `preventDefault()` and `stopPropagation()` while `now < movedUntil`, so neither the title link nor Pin nor Delete acts. Keyboard activation (Enter or Space, `event.detail === 0`) is never guarded. Hover transitions inside the tile don't arm it.
- **Tooltips:** a `Tip` starts its rest only on a real pointer move (`pointermove` at a new screen position), as `rowCard` does since visual identity's branch review, so a tile sliding under a still pointer opens no tooltip. Applied to `Tip.vue` for every use; rows don't move under a held pointer, so the table is unaffected.
- **Scroll:** the UI makes no programmatic scroll on a listing (no `scrollTo`, `scrollBy`, `scrollIntoView` or `scrollTop` write). Tiles arriving above the window push the content below them down; the browser may or may not anchor, and this plan doesn't rely on it.

### D6. Details on the Tile, Not a Popover

The tile shows what the page card adds beyond the row that a glance needs: the undelivered line (D3). The agent dot's tooltip names its state ("Agent working", "Running unattended", "Agent idle"). The last-hook time stays on the page view and in the table's page card.

### D7. Previews: Every Page Live, Rendered Near the Screen (Owner Note 2)

- **Data live for every listed page (this design's reading of the note; Q3):** `HeldList` calls `usePagePreviews(ids)` (new, in `web/src/data/usePagePreview.ts`; `ids: Ref<readonly string[]>`, returns `ComputedRef<ReadonlyMap<string, PreviewEntry>>`) with `layout === 'cards' ? shownIds : []`, where `shownIds` is every id any section shows, deduplicated. It calls `store.watch` for each id it gains and `release` for each it loses, and releases all on unmount or on switching to List. Watched entries are never evicted and are re-read on every event that names them (visual identity D10), so a tile's data is current whether or not it is drawn. The first show reads `ceil(n / 50)` batch requests.
- **The store's rules are unchanged.** It never serves stale data: an event that names an unwatched entry drops it. Its 60 s keep for unwatched entries serves the table's page card and the finder pane. With 100 or more tiles watched, the 100-entry cap leaves no room for unwatched entries, so in Cards the finder pane reads each highlighted page afresh; the cap's wording becomes "at most 100 entries but never drop a watched one" (MODIFIED Shared Page Store), which is what `trim()` does.
- **Rendering window:** `web/src/list/nearScreen.ts` exports `useNearScreen(el: Ref<HTMLElement | undefined>): Ref<boolean>`, following one shared `IntersectionObserver` (root: the viewport; `rootMargin: '100% 0px'`). That counts one screen below as near, as the owner asked, and one screen above too, so scrolling back up draws at once; this is this plan's reading. A tile draws `PagePreview` only while near; otherwise its frame shows the still preview skeleton. A tile leaving the window unmounts its preview; coming near, it draws at once from the store's current entry.
- **`PagePreview` sizes:** a `size: 'card' | 'tile'` prop, default `card` (today's 24 × 15 rem at 50%). `tile`: canvas 48 rem wide at `TILE_PREVIEW_SCALE = 0.4` (19.2 rem drawn), frame 12 rem tall and as wide as the tile, clipped. Both keep the inert, `aria-hidden` frame, the id scope, the report body, and "Preview unavailable" on a failed read.
- **Cost check:** reads a listing causes are batched by the store (one request per 16 ms window); tiles drawn are bounded by the window (about 18 at three across on a laptop screen); a session's turn change re-reads that session's listed pages in one batch (the preview carries `owner`), which is accepted (Risks).

### D8. Docs

- `DESIGN.md`: Overview (the grid exception to "nothing moves"), Layout (the card grid and the tile's lines), Motion (`--ao-motion-move`, the grid's slide and fade, sections, the click guard), Components (Layout Switch; Card Grid and Tiles; the Tooltips rest rule), Icons (`List`, `LayoutGrid`), Voice ("List", "Cards", "Layout"), Do's and Don'ts (motion only for the grid's moves). Front matter gains `page-tile` and `page-tile-dark` (surface, ink, `body-sm`, `lg` radius, 12 px padding, `width: 19rem`).
- `README.md`: the page list section names the two layouts and the switch.
- `docs/roadmap.md`: the Card layout row links this change and says Planned, then Done when archived.

## Global Constraints

- Every colour from a `--ao-*` property (`css_uses_only_theme_properties`); no inline `style` attribute or `<style>` in markup (CSP unchanged); positions and sizes set at run time go through Vue's `:style` or element `.style` (CSSOM), as the page card's do.
- Constants: `TILE_MIN_REM = 19`, `TILE_GAP = 16px`, `TILE_PREVIEW_SCALE = 0.4`, `TILE_CANVAS_REM = 48`, `TILE_FRAME_REM = 12`, `NEAR_SCREEN_MARGIN = '100% 0px'`, `TILE_CLICK_GUARD_MS = 300`, `LAYOUT_KEY = 'ao-layout'`; CSS `--ao-motion-move: 200ms cubic-bezier(0.2, 0, 0, 1)`.
- UI copy (our own words): group "Layout", buttons "List" and "Cards"; "<n> answers not yet delivered" ("answer" for 1); every other word as in the row and the table.
- The hard rule: no listing, event, store read or animation changes the route, moves focus (beyond today's release rule for focus already inside), scrolls the view, or opens a dialog, finder, page card or tooltip.
- Previews go only through `POST /api/page-previews`.

## Interfaces per Task Group

| Group | Consumes | Produces |
|---|---|---|
| 1 Design document and tokens | D3, D5, D8 | `DESIGN.md` sections, `page-tile` tokens, `--ao-motion-move`, `layoutList`/`layoutCards` icons |
| 2 Many previews and the window | D7, the page store | `usePagePreviews(ids)`, `useNearScreen(el)`, `PagePreview` `size="tile"` |
| 3 Layout switch | D2, group 1 | `layout.ts`, `LayoutSwitch.vue` in both views |
| 4 Card grid | D3, D4 (layout only), D6, groups 1–3 | `PageTile.vue`, `TileSkeleton.vue`, `HeldList` `layout` prop, windowed previews in tiles |
| 5 Hold and motion | D4 (`holdOnPointer`, `keyboardFocusIn`, `dialogOpenIn`), D5, group 4 | keyboard-focus hold in cards, `TransitionGroup` tile and section moves, inert leaving tiles, click guard, the `Tip` real-move rule |
| 6 Accessibility, docs, roadmap | all | axe and keyboard checks over the grid, README, roadmap |

## Review Focus

- The hard rule under the new motion: no path where a listing, event or animation focuses, scrolls or opens anything; release with focus outside never touches focus.
- `HeldList` shared by two layouts: the table's hold tests must still pass unchanged; `holdOnPointer: false` must not leak into the list layout.
- Store use: every handle released (switching layouts, sections changing, unmount); no request per tile; no duplicate watch; first show reads in batches.
- Windowing: tiles far from the screen draw no preview; a tile coming near draws from current data without a new request.
- Motion paths: the guard arms from position changes, not CSS transitions; leaving tiles are inert and unaddressable; sections slide; reduced motion still arms the guard.
- Accessibility: list semantics, names and tooltips as in rows, the stretched link not swallowing Pin and Delete, focus rings, the guard never blocking the keyboard.

## Risks / Trade-offs

- **A still pointer no longer holds the grid** (owner choice). A tile can slide away just before a click; the click guard covers the moment it moves and 300 ms after. Keyboard users are held by focus.
- **`:focus-visible` as the hold test** follows the browser's own heuristic for keyboard focus; a programmatic focus after a keyboard action counts as keyboard focus, which is what a release's focus restore needs.
- **Every listed page is watched in cards.** A session's turn change re-reads all of its listed pages (their preview's `owner` changes) in one batched request, though the tile draws the owner from the listing. Accepted for a one-person local tool; if it shows up, a later change can let a watch ignore owner events.
- **FLIP in a CSS grid with leaving items** needs the leaving tile taken out of flow at its last box; the tests check neighbours slide and nothing jumps.
- **Two places now animate on an agent's change**, against `DESIGN.md`'s old principle; recorded as the owner's exception for the grid.
- **Escape closing a confirm opened by mouse** likely leaves the focus put back on Delete `:focus-visible`, so the grid stays held until focus moves on. A key was used; accepted.
- **A move caused only by a tile above getting taller** (a retitle wrapping to a second line) isn't click-guarded: the guard keys on index and section top. Accepted; the shift is small.
- **`realMove` counts a move as real when no pointer move has been seen since load.** This was already so in `rowCard`; now `Tip` shares it.

## Assumptions

- The owner's answers and notes in D1 stand as recorded, and Q1–Q5 confirm or redirect D2, D4, D5 and D7 before implementation.
- `IntersectionObserver` and `TransitionGroup` move transitions behave in Chromium (the e2e browser) as specified; the post-merge check looks at them in the owner's own browser.
- A listing holds at most a few hundred pages.

## Baseline

At `f00f6e7` every acceptance command passed (157 unit tests, 114 e2e tests). Under heavy load from other sessions on the machine (load average 100 to 390), the full e2e run on this branch failed `perf.spec` `page_load_p95_under_200ms`, and once `delete.spec` `delete_page_from_header_with_confirm`. That failure's snapshot shows the List table held under the pointer, so the deleted row greyed in place; this branch doesn't change the List hold. Both are timing under load: re-run them on a quiet machine before the PR.

## As-built Notes

- **Group 5 (hold and motion).** `HeldList` takes `holdOnPointer` (the views pass `layout === 'list'`); `PageTile` takes `movedUntil?: number` on the `performance.now()` clock. In Cards a small functional wrapper puts the sections in a `TransitionGroup` named `held-section`; in List it returns the sections as they are. Tiles use the group name `tile`. A leaving section, like a leaving tile, is placed at its last box, inert; `.section + .section h2` skips a leaving section so the one below doesn't jump by the margin when it goes. The section `<ul>` is `hidden` while it has no tiles and none leaving. The real-move check moved from `rowCard.ts` to `web/src/ui/pointer.ts`, shared by `rowCard` and `Tip`; the `:focus-visible` check moved from `Tip.vue` to `keyboardFocus` in `web/src/text/focus.ts`, shared by `Tip` and `HeldList`. The guard runs about the move plus 300 ms (about 500 ms, 300 ms under reduced motion) after every release, the user's own pin or delete included, so `card_pin_and_delete_work_like_rows` waits it out before its Delete click. `TILE_MOVE_MS` and `TILE_CLICK_GUARD_MS` live in `web/src/list/motion.ts`; `tile_move_constant_matches_motion_move` checks the first against the token. The focus repair after an agent's change focuses with `preventScroll`, so it never scrolls the view (`click_focus_repair_never_scrolls`); a release you caused (`ownMove`) puts focus back as before. `grid_holds_while_focus_inside` and `leaving_card_never_takes_focus` passed before group 5 (the old keyboard hold and instant removal already met them); they guard the new paths.
- **Files beyond the plan's list.** Group 4 moved the fields, Pin, focus tracking and gone guard a row and a tile share from `PageRow.vue` into `web/src/list/listedPage.ts`; `PageRow`'s behaviour is unchanged. Group 5 added `web/src/list/motion.ts` (the guard constants) and `web/src/ui/pointer.ts` (the real-move check, moved out of `rowCard.ts`), and `keyboardFocus` in `web/src/text/focus.ts` (moved out of `Tip.vue`). `Tip`'s rest now starts, and restarts, on every real pointer move over it rather than on entering, for every tooltip, the table's included.
- **Branch review fixes.** Every tile's and section's box is read before an update that may remove some (`onBeforeUpdate`), and a leaving one is held at that box, so several leaving at once each stay at their own place (`leaving_cards_stay_at_their_own_last_box`). In Cards a release started by the hold ending (focus leaving, a mouse click inside included) puts focus back with `preventScroll` (`releasing_a_keyboard_hold_by_mouse_never_scrolls`, under reduced motion, where no slide keeps the moved control on screen at focus time); Show Now, your own pin or delete, and the List layout put focus back as before.
- **Group 6 (accessibility, docs, roadmap).** Axe found nothing serious or critical on the card grid or its skeleton, in light or dark, so no grid code changed. The axe test reloads the list in Cards with its listing held for the skeleton, checks the grid once its previews are drawn, then switches back to List for the screens after it. `card_grid_works_from_keyboard` also presses Space on Cards and on Pin, and Enter on the second card's title, which opens its page. Until the archive step, the roadmap's Card layout row links the active change and reads "In progress on `feat/add-card-layout`"; the archive step sets the archive link and "Done; archived, specs in `openspec/specs/`".

## Review Record

| Round | Reviewer | Material findings | Changes |
|---|---|---|---|
| 1 (12/5/2026) | Fresh general-purpose subagent, adversarial plan review | 9: the tile footer could not fit the repo at three across; List Table Layout, Loading States and What Releases the Hold contradicted the grid but were not modified; `grid_holds_while_focus_inside` expected 1 change and focus on Pin after Show Now (it is 2, and focus goes to the list); the click guard armed on hover transitions, never under reduced motion, and could not stop Pin's and Delete's handlers; a mouse click on Pin froze the grid (focus), undecided with the owner; a release could focus a leaving tile; the Waiting on You section appearing or going made All Pages jump; `offscreen_preview_data_stays_live` moved its page on screen under the default sort; groups 2 and 3 tiered T1 though they add exported interfaces | Repo and age on their own meta line with a fit check (D3); MODIFIED List Table Layout, Loading States, What Releases the Hold and Shared Page Store; scenario fixed (2 changes, focus to the list) plus `card_gone_page_greys_and_keeps_focus` as a scenario; guard armed by `HeldList` from index changes, capture-phase click stop, keyboard never guarded, armed under reduced motion (D5); keyboard focus only holds, dialogs hold, as Q5 (D4); leaving tiles inert without `data-row` (`leaving_card_never_takes_focus`); sections slide (`waiting_section_comes_and_goes_without_a_jump`); the off-screen test sorts Newest; groups 2 and 3 are T2. Minor: store cap wording and the Cards finder effect in D7 and Q3; `usePagePreviews` gating, types and `switching_to_list_releases_every_preview_watch`; `Tip` real-move rule (`tooltip_never_opens_from_a_card_sliding_under_the_pointer`); scroll rule stated as no programmatic scroll with a spy; tile tokens tested by a new test name; group 4 extends the layout test; reduced motion covered by the existing block; the clock test steps with `runFor`; one screen behind recorded as a reading |
| 2 (12/5/2026) | Same reviewer, confirmation pass | 8 of 9 resolved. 2 new: with click focus not holding, a listing that moves or removes the focused tile dropped focus to the body (an agent moving focus); the `Tip` real-move rule broke every `Tip.test.ts` rest, which 5.1 said stayed unchanged | D5 repairs focus lost during an unheld apply, quietly, to the same control or the grid (`click_focus_survives_a_card_moving_or_leaving`); 5.1 names `Tip.test.ts` as changed (a `pointermove` after each `pointerenter`) and adds `tip_ignores_enter_without_a_move`. Minor: store cap wording matches `trim()`; tile width 20.7 rem; leaving sections out of flow; scenarios say transform animation |
| 3 (12/5/2026) | Same reviewer, confirmation pass | 0. Both round 2 findings and the three minors resolved. Minor: the sections could slide twice (move class plus a hand-written FLIP); the section group wasn't limited to Cards | Sections slide by their group's move class only; the section group exists only in Cards. The reviewer stated no further material findings |
