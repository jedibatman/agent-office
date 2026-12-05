# Proposal: Add UX Polish

## Why

The owner's interview (12/4/2026, in `docs/reference/it-ux.md` §11) named three things that get in the way: finding the right page, pages piling up, and, worst of all, being pulled away mid-answer by another session's page. Live updates are the must-have. The gap table (§12) shows agent-office already avoids the pull-away by design, but is behind It on finding and tidying pages, on saying whether the agent is working, and on noticing a newly waiting page without leaving the one you are on.

**Goal:** before the M5 side-by-side week, make agent-office's page list quick to search, sort and tidy, show whether each page's agent is working, and say when a page starts waiting, all without anything an agent does moving the screen.

## What Changes

- **Store and schema (version 5).** Pages gain `pinned_ms` and `updated_ms` (the later of the last publish and the last state patch). Page summaries add `updated_ms`, `pinned_ms` and their Held and Claimed counts. Sessions get a display label made from their folder (the repo name; worktree folders map to their repo), never sending the folder itself. A hook that changes a session's turn sends a new `SessionChanged` event; pinning sends `PagePinned`.
- **Browser API.** `GET /api/pages` adds a `sessions` map (label, turn, last hook time, open run) for the pages' owners. `GET /api/pages/{id}` adds the same as `owner`. New `PUT /api/pages/{id}/pin`.
- **Page list.** Rows show title, type, Waiting or Closed, the owner's label, a Working dot and a relative age, with Pin and Delete buttons. A search box, a Waiting, Open or Closed filter and four sorts (Recently Changed by default), kept in the URL. Pinned pages come first. The list holds its order while the pointer or focus is inside it. Clear Closed Pages deletes closed, unpinned pages with nothing undelivered, after a confirm step.
- **Finder.** Command-K or Ctrl-K opens a keyboard finder over the same matcher: Waiting first, then by last change.
- **Agent status.** The page header gets a made-by line ("By agent-office · Working · changed 4 min ago") and a Message button that focuses the message box. List rows show the same Working or Running Unattended state.
- **Toasts.** A short in-app toast when a page starts waiting, with Open and Dismiss. It never moves focus or navigates.
- **Errors and accessibility.** A Try Again button on page read errors; an accessibility pass checked by axe in the end-to-end suite, in light and dark.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `page-store`: pins, last change time, richer page summaries.
- `session-tracking`: session labels and the owner status the browser reads.
- `live-updates`: `SessionChanged` and `PagePinned` events.
- `browser-api`: the `sessions` map, the page's `owner`, the pin route.
- `browser-ui`: list rows, search, sort and filter, finder, pins, row delete, Clear Closed Pages, holding the list still, toasts, the agent indicator, the made-by line, the Message button, Try Again, the accessibility check, and an explicit rule that nothing an agent does moves the screen.
- `service-lifecycle`: schema version 5.

## Impact

- **New code:** `crates/ao-core/src/migrations/0005_list_fields.sql`; `web/src/list/` (model, row, toolbar, held list, row delete, Clear Closed), `web/src/find/` (matcher, finder), `web/src/toast/` (`toasts.ts`, `Toasts.vue`), `web/src/agent/` (`indicator.ts`, `AgentDot.vue`), `web/src/pages/deletePage.ts`, `web/src/text/{age.ts,focus.ts}`; e2e specs `list`, `finder`, `toast`, `agent` and `a11y`.
- **Changed code:** `crates/ao-core/src/{db.rs,events.rs,model.rs,pages.rs,sessions.rs}`, `crates/agent-office/src/service/{browser_api.rs,runner.rs}`, `web/src/{types.ts,api.ts,live.ts,App.vue,app.css}`, `web/src/views/{PageList.vue,Waiting.vue,PageView.vue}`, `web/src/pages/{PageHeader.vue,DeleteConfirm.vue}`, `web/src/answer/MessageBox.vue`, `web/e2e/{harness.ts,delete.spec.ts}`, `web/package.json`, `README.md`, `docs/roadmap.md`.
- **Schema:** version 5, two columns. One-way, as earlier upgrades (see `design.md`, Migration Plan).
- **Ordering:** built after `add-unattended-reopen` (M4) merges; it changes the same API, event, model and web files and takes schema version 4. `add-page-delete` is already on `main`.
- **Dependencies:** one new dev dependency, `@axe-core/playwright`.
