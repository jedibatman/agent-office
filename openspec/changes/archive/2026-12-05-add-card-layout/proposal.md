# Proposal: Add Card Layout

## Why

The visual identity change gave every page a live preview, but only one at a time: in the page card that opens over a row and in the finder's pane. The owner asked for a thumbnail card layout he can switch to instead of the striped table, so he can see what is on many pages at once. The visual identity change left it as this follow-up, built on the same page store, batch preview route and preview components.

**Goal:** a card grid for All Pages and Waiting on You, switched from the toolbar and remembered in the browser, whose cards show each page's live preview with the same fields and actions as a row, at a cost that follows what is on screen.

## What Changes

- **Layout switch.** A List and Cards toggle at the right end of the list toolbar, and the same toggle on Waiting on You. The choice is kept in this browser's local storage; the first visit shows the table.
- **Card grid.** Three cards across at the full main column. Each card has its page's preview, drawn at 40% in a 12 rem frame, then the title and the row's fields: type icon, repo, Waiting or Closed, agent dot, age, Pin and Delete (always visible), and "n answers not yet delivered" when there are any. Waiting on You stays above All Pages as its own grid. No page card opens over the grid.
- **Live data, windowed rendering.** The grid watches every listed page's preview through the page store, so every card's data is live. Only cards within one screen of view draw their preview; the rest show a placeholder until they come near, then draw at once from data already current.
- **Holding still in a grid.** The grid holds its order only while keyboard focus is inside it. Under the pointer alone, changes apply at once and cards slide to their new places with a short, snappy animation, so nothing jumps; none under reduced motion.
- **Docs.** `DESIGN.md` gains the grid, the card, the switch, the layout icons and the move animation; README and roadmap follow.

## Capabilities

### Modified Capabilities

- `browser-ui`: the layout switch, the card grid, windowed previews, the grid's hold and motion, the accessibility check.
- `visual-identity`: reduced motion covers the grid's moves.

## Impact

- **New code:** `web/src/list/layout.ts`, `web/src/list/LayoutSwitch.vue`, `web/src/list/PageTile.vue`, `web/src/list/nearScreen.ts`, `web/src/list/TileSkeleton.vue`, `web/src/list/listedPage.ts` (what a row and a tile share, moved out of `PageRow.vue`), `web/src/list/motion.ts`, `web/src/ui/pointer.ts`, `usePagePreviews` in `web/src/data/usePagePreview.ts`; new e2e spec `web/e2e/grid.spec.ts`.
- **Changed code:** `web/src/list/HeldList.vue` (a cards layout and a pointer-hold switch), `web/src/list/ListToolbar.vue`, `web/src/views/{PageList,Waiting}.vue`, `web/src/preview/PagePreview.vue` (a tile size), `web/src/icons/map.ts`, `web/src/app.css`, `web/src/theme.css` (one motion property), `web/src/list/PageRow.vue` (its shared parts moved out, behaviour unchanged), `web/src/preview/rowCard.ts` (the real-move check moved out), `web/src/icons/Tip.vue` (the rest starts on a real move, for every tooltip), `web/src/text/focus.ts` (`keyboardFocus`), `DESIGN.md`, `web/e2e/{a11y,theme}.spec.ts`, `README.md`, `docs/roadmap.md`.
- **No service, API or schema change.** Previews keep going through `POST /api/page-previews`.
- **No new dependencies.**
