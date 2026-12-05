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
- Keep the hard rule: nothing an agent does changes the route, moves focus, scrolls the view, or opens a dialog, finder or card.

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

The two notes refine the picks. D5 and D7 hold this design's reading of them. The plan page asks four questions before implementation: Q1 the move animation (D5), Q2 the click guard (D5), Q3 the reading of "live" (D7), and Q4 whether Waiting on You gets its own switch (D2).

**Reverses an earlier rule for the grid only.** `DESIGN.md` says "Nothing moves or flashes on its own" and "Motion … never draws attention to what an agent did", and the table holds still under the pointer. In the card layout the owner chose that the grid stays current under a still pointer, with its changes animated. The table keeps today's rule. `DESIGN.md` records the exception (group 1).

### D2. Layout Switch

- `web/src/list/LayoutSwitch.vue`: a `role="group"` named "Layout" with two icon buttons, "List" and "Cards", each with `aria-pressed`, a 16 px icon (`layoutList` → Lucide `List`, `layoutCards` → Lucide `LayoutGrid`) and a `Tip` repeating its name. Pressing the pressed one does nothing.
- **Placement (Q4):** the right end of `ListToolbar.vue` (after Clear Closed Pages), and the right end of a toolbar row of its own at the top of `Waiting.vue`, which has no toolbar today.
- **Persistence:** `web/src/list/layout.ts` holds one module-level `layout: Ref<'list' | 'cards'>`, read once at app start from `localStorage['ao-layout']` (anything other than `cards` reads as `list`, so the first visit is the table) and written on every change. Both views share it. Another open tab picks a change up on its next load, not live: no tab's screen changes without its own input. A storage error (private mode, quota) keeps the in-memory choice and is otherwise ignored.
- Switching keeps the query (`q`, `show`, `sort`), focus stays on the pressed button, and the view does not scroll.

### D3. Grid and Tile

- **Grid:** each section's tiles are a list (`<ul role="list">`, one `<li>` per tile) laid out as `grid-template-columns: repeat(auto-fill, minmax(19rem, 1fr))` with a 16 px (`lg`) gap. At the 64 rem main column that is three across; a narrower window gives two or one. Section headings (Waiting on You, All Pages) and the held line stay as in the table.
- **Tile** (`web/src/list/PageTile.vue`), top to bottom:
  - **Preview frame:** the full tile width, 12 rem tall, `stripe` ground, clipped, with the bottom fade the page card's frame has. Inside, `PagePreview` at its `tile` size (D7).
  - **Title:** the title link in `row-title`, at most two lines then an ellipsis, whole in its accessible name. The link's `::after` stretches over the preview and title, so a click there opens the page; the footer's controls sit above it.
  - **Undelivered line:** "<n> answers not yet delivered" ("answer" for 1), from `held + claimed`, in `body-sm` `waiting`, only when the count is above 0. The line's space is always kept so tiles in a row stay the same height.
  - **Footer, one line, fixed widths so fields line up across tiles:** type icon (1.5 rem, named "<Type> page", tooltip), repo (the rest, muted, ellipsis), state pill (5.75 rem: Waiting or Closed or nothing), agent dot (1.75 rem, named and with tooltip as in the row), age (4.5 rem, tabular, right-aligned), Pin toggle and Delete icon button (2 rem each, always visible, named "Pin <title>" and "Delete <title>").
  - **Look:** `surface`, `lg` radius, 1 px `line` edge, Elevation 1, `md` padding around the body; a waiting tile has the 3 px `waiting` left edge; the pointer over a tile turns its edge `control`. A tile whose page is gone greys as a gone row does.
- **Keyboard:** Tab goes title, Pin, Delete in each tile, tile after tile in reading order. No arrow-key grid navigation. Focus rings as everywhere.
- **No page card in the grid.** `useRowCard` is not used by tiles: resting, focusing or clicking never opens a popover. The finder keeps its preview pane.
- **Skeleton:** until the first listing, the grid view shows six skeleton tiles (frame block, title block, footer blocks) and the visually hidden "Loading pages" status, as the table's skeleton does (`TileSkeleton.vue`).
- Pin, Delete (with `RowDelete`'s modal confirm), acts and focus after a successful delete (the view's `h1`) work exactly as from a row; `PageTile` emits the same `delete` and `acted` events as `PageRow`.

### D4. Held List in Two Layouts

- `HeldList.vue` takes `layout: 'list' | 'cards'` and draws each section as today's table or as D3's grid; sections, the held line, Show Now, acts, `RowDelete` and the focus-restore logic are shared. `data-row` and `data-role` stay on each tile and its controls, so a release puts focus back on the same control of the same tile.
- It also takes `holdOnPointer: boolean` (true for the list, false for cards). With it false, `holding` is `focusIn || cardOpenIn(…)` (no card can open in the grid, so in practice focus alone), and pointer enter and leave neither hold nor release.

### D5. The Grid Follows Changes, Animated (Owner Note 1)

- **When the grid applies a listing:** at once while focus is outside it (whatever the pointer does); while focus is inside, held exactly as the table is (rows stay, a gone tile greys, "n changes waiting" with Show Now), released by focus leaving, Show Now, or the first listing that shows a pin or delete made from it.
- **Animation (this design's reading of the note):** each section's `<ul>` is a `TransitionGroup`. Tiles that change place slide there (FLIP via `move-class`) over `--ao-motion-move` (200 ms, `cubic-bezier(0.2, 0, 0, 1)`: fast start, soft landing); new tiles fade and scale in from 96% over `--ao-motion-fast`; removed tiles fade out over `--ao-motion-fast`, held at their last box (absolutely placed in the section, which is `position: relative`) so their neighbours slide into the gap rather than jump. Plan question Q1.
- **Under reduced motion** every one of these is off: tiles appear, move and vanish at once (the existing `prefers-reduced-motion` block gains the tile classes).
- **Click guard (Q2):** a `pointerdown` on a tile that is moving or entering, or whose move ended less than `TILE_CLICK_GUARD_MS` (300 ms) before, is cancelled (`preventDefault` on `pointerdown` and the `click` that follows), so a click lands only on the tile that was under the pointer when you aimed. Keyboard activation is never guarded (focus holds the grid, so its tiles don't move).
- **Scroll:** the UI never scrolls on a listing. The browser's own scroll anchoring (`overflow-anchor: auto`, the default; nothing in `app.css` turns it off) keeps the tiles you are looking at where they are when tiles arrive above.
- Focus: a release made while focus is outside the grid never touches focus (today's `release(false)`).

### D6. Details on the Tile, Not a Popover

The tile shows what the page card adds beyond the row that a glance needs: the undelivered line (D3). The agent dot's tooltip names its state ("Agent working", "Running unattended", "Agent idle"). The last-hook time stays on the page view and in the table's page card.

### D7. Previews: Every Page Live, Rendered Near the Screen (Owner Note 2)

- **Data live for every listed page (this design's reading of the note, Q3):** in the cards layout `HeldList` watches the preview of every page any of its sections shows, through `usePagePreviews(ids)` (new, in `web/src/data/usePagePreview.ts`): it calls `store.watch` for each id it gains and `release` for each it loses, and releases all on unmount, giving a reactive `Map<id, PreviewEntry>`. Watched entries are never evicted and are re-read on every event that names them (D10 of visual identity), so a tile's data is current whether or not it is drawn. The first show reads every listed page in `ceil(n / 50)` batch requests.
- **The store's cache rule is unchanged.** It never serves stale data: an event that names an unwatched entry drops it. Its 60 s keep for unwatched entries is what makes the table's page card and the finder pane fast; the grid's entries are all watched, so it never applies to them.
- **Rendering window:** `web/src/list/nearScreen.ts` exports `useNearScreen(el)`, a `Ref<boolean>` that follows one shared `IntersectionObserver` (root: the viewport; `rootMargin: '100% 0px'`, so one screen above and one below count as near). A tile draws `PagePreview` only while near; otherwise its frame shows the still preview skeleton (no shimmer). A tile leaving the window unmounts its preview, freeing its components; coming near, it draws at once from the store's current entry.
- **`PagePreview` sizes:** a `size: 'card' | 'tile'` prop, default `card` (today's 24 × 15 rem at 50%). `tile`: canvas 48 rem wide at `TILE_PREVIEW_SCALE = 0.4` (19.2 rem drawn), frame 12 rem tall and as wide as the tile, clipped. Both keep the inert, `aria-hidden` frame, the id scope, the report body, and "Preview unavailable" on a failed read.
- **Cost check:** the store batches the reads a listing causes into one request per 16 ms window; tiles drawn are bounded by the window (about 18 at three across on a laptop screen); a session's turn change re-reads that session's listed pages in one batch (the preview carries `owner`), which is accepted (Risks).

### D8. Docs

- `DESIGN.md`: Overview (the grid exception to "nothing moves"), Layout (the card grid), Motion (`--ao-motion-move`, the grid's slide, fade and click guard), Components (Layout Switch; Card Grid and Tiles), Icons (`List`, `LayoutGrid`), Voice ("List", "Cards", "Layout"), Do's and Don'ts (motion only for the grid's moves). Front matter gains `page-tile` and `page-tile-dark` (surface, ink, `body-sm`, `lg` radius, 12 px padding, `width: 19rem`).
- `README.md`: the page list section names the two layouts and the switch.
- `docs/roadmap.md`: the Card layout row links this change and says Planned, then Done when archived.

## Global Constraints

- Every colour from a `--ao-*` property (`css_uses_only_theme_properties`); no inline `style` attribute or `<style>` in markup (CSP unchanged); positions and sizes set at run time go through Vue's `:style` (CSSOM), as the page card's do.
- Constants: `TILE_MIN_REM = 19`, `TILE_GAP = 16px`, `TILE_PREVIEW_SCALE = 0.4`, `TILE_CANVAS_REM = 48`, `TILE_FRAME_REM = 12`, `NEAR_SCREEN_MARGIN = '100% 0px'`, `TILE_CLICK_GUARD_MS = 300`, `LAYOUT_KEY = 'ao-layout'`; CSS `--ao-motion-move: 200ms cubic-bezier(0.2, 0, 0, 1)`.
- UI copy (our own words): group "Layout", buttons "List" and "Cards"; "<n> answers not yet delivered" ("answer" for 1); every other word as in the row and the table.
- The hard rule: no listing, event, store read or animation changes the route, moves focus, scrolls the view, or opens a dialog, finder or page card.
- Previews go only through `POST /api/page-previews` (`previews_read_only_through_the_batch_route` keeps passing; the grid adds its own check).

## Interfaces per Task Group

| Group | Consumes | Produces |
|---|---|---|
| 1 Design document and tokens | D3, D5, D8 | `DESIGN.md` sections, `page-tile` tokens, `--ao-motion-move`, `layoutList`/`layoutCards` icons |
| 2 Many previews and the window | D7, the page store | `usePagePreviews(ids)`, `useNearScreen(el)`, `PagePreview` `size="tile"` |
| 3 Layout switch | D2, group 1 | `layout.ts`, `LayoutSwitch.vue` in both views |
| 4 Card grid | D3, D4 (layout only), D6, groups 1–3 | `PageTile.vue`, `TileSkeleton.vue`, `HeldList` `layout` prop, windowed previews in tiles |
| 5 Hold and motion | D4 (`holdOnPointer`), D5, group 4 | focus-only hold in cards, `TransitionGroup` moves, click guard, reduced motion |
| 6 Accessibility, docs, roadmap | all | axe and keyboard checks over the grid, README, roadmap |

## Review Focus

- The hard rule under the new motion: no path where a listing, event or animation focuses, scrolls or opens anything; release with focus outside never touches focus.
- `HeldList` shared by two layouts: the table's hold tests must still pass unchanged; `holdOnPointer: false` must not leak into the list layout.
- Store use: every handle released (switching layouts, sections changing, unmount); no request per tile; no duplicate watch; first show reads in batches.
- Windowing: tiles far from the screen draw no preview; a tile coming near draws from current data without a new request.
- Accessibility: list semantics, names and tooltips as in rows, the stretched link not swallowing Pin and Delete, focus rings, the guard never blocking the keyboard.

## Risks / Trade-offs

- **A still pointer no longer holds the grid** (owner choice). A tile can slide away just before a click; the click guard covers the moment it moves and 300 ms after. Keyboard users are held by focus.
- **Every listed page is watched in cards.** A session's turn change re-reads all of its listed pages (their preview's `owner` changes) in one batched request, though the tile draws the owner from the listing. Accepted for a one-person local tool; if it shows up, a later change can let a watch ignore owner events.
- **FLIP in a CSS grid with leaving items** needs the leaving tile taken out of flow at its last box; the tests check neighbours slide and nothing jumps.
- **Two places now animate on an agent's change**, against `DESIGN.md`'s old principle; recorded as the owner's exception for the grid.

## Assumptions

- The owner's answers and notes in D1 stand as recorded, and Q1–Q4 confirm or redirect D2, D5 and D7 before implementation.
- `IntersectionObserver` and `TransitionGroup` move transitions behave in Chromium (the e2e browser) as specified; the post-merge check looks at them in the owner's own browser.
- A listing holds at most a few hundred pages.

## Review Record

| Round | Reviewer | Material findings | Changes |
|---|---|---|---|
