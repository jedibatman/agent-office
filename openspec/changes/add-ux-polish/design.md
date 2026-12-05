# Design: Add UX Polish

## Context

See `proposal.md` for why. Sources: the plain-language UX reference `docs/reference/it-ux.md` (its gap table, §12, and §13; behaviour only, our own names and wording), the owner's interview in its §11, the main specs in `openspec/specs/`, the UI code under `web/src/`, and the `add-unattended-reopen` (M4) change, merged as PR 7.

**Shape of the change.** A small store change (two columns, two events, a label and an owner-status read) feeds two widened reads and one new route. Almost everything else is browser work on data the UI already holds: the page list, a matcher shared by search and the finder, toasts driven by changes to `waiting`, and an indicator driven by the owner status. No new polling: every live change still comes from the event stream; the only timers are display timers (ages, the stale-turn moment, toast countdowns), which never read anything.

**Ordering.** `add-page-delete` is merged on `main` (schema version 3). M4 merged before this change was built (PR 7): it adds migration `0004` (schema version 4), the `unattended` field on the page read, `RunChanged` and `SettingChanged` events, `run_open` on session status, a Settings view linked from the header, and a run banner in the page view. It changes `crates/ao-core/src/{db.rs,events.rs,model.rs,pages.rs,sessions.rs}`, `browser_api.rs`, `web/src/{types.ts,live.ts,App.vue}`, `PageHeader.vue`, `PageView.vue` and `docs/roadmap.md`, all of which this change also touches, plus `crates/agent-office/src/service/runner.rs`, whose `names_session` matches every `Event`. This change is built after M4 merges: task group 0 merges `main` and re-syncs the one MODIFIED requirement M4 also modifies (`service-lifecycle` "Single Writer Store", written here as M4's text with version 5 added).

**Group 0 drift check (12/4/2026).** M4 merged as PR 7 (merge commit 42e4979) with `0004_unattended.sql` at schema version 4, as assumed, so `0005` and version 5 stand. M4's final text of the `migration_0004_adds_unattended_setting` scenario adds "and the page's cleared unattended request"; this change's "Single Writer Store" delta now carries it. The `browser-api` "Page List With Waiting on You" and `page-store` "Page Listing" deltas equal the merged text plus only this change's additions. M4's page read names the run `unattended.run`, and `usePage` already re-reads on `run_changed` for its page's session, so group 3 adds nothing for it. The baseline after the merge passed every Acceptance Command (no pre-existing failures).

## Goals / Non-Goals

**Goals:**
- Find any page in a few keystrokes, from the list or from anywhere with Command-K.
- See at a glance which pages wait on you, which are closed, whose they are, how fresh they are, and whether their agent is working.
- Tidy the list: pin what matters, delete from the row, clear closed pages in one step without losing an undelivered answer.
- Notice a newly waiting page without being moved off the one you are on.
- Keep the owner's hard rule: nothing an agent does changes what the screen shows or where focus is.

**Non-Goals:**
- Displays, screen locks, sending pages to screens, network choices (owner never uses them).
- Phone access, browser push (laptop only; M4 adds macOS notifications).
- Live page previews, agent "say" lines, the tour.
- A notifications tray or bell; the Waiting on You view and its count fill that role.
- Full-text search over page content (owner decision; see Deferred).
- Showing whether an idle agent has a `wait` connected (owner decision).

## Global Constraints

- **Schema:** migration `crates/ao-core/src/migrations/0005_list_fields.sql`, schema version 5 (after M4's 4):
  ```sql
  ALTER TABLE pages ADD COLUMN pinned_ms INTEGER;
  ALTER TABLE pages ADD COLUMN updated_ms INTEGER NOT NULL DEFAULT 0;
  UPDATE pages SET updated_ms = coalesce(
      (SELECT v.created_ms FROM page_versions v
        WHERE v.page_id = pages.id AND v.version = pages.current_version),
      pages.created_ms);
  ```
- **Events** (`crates/ao-core/src/events.rs`): `Event::SessionChanged { session: SessionId, turn: Turn }` as `{"type": "session_changed", "session", "turn"}`, and `Event::PagePinned { page: PageId, pinned: bool }` as `{"type": "page_pinned", "page", "pinned"}`. Both go out only after commit, through the existing `tx.emit`.
- **Page summary** (`model.rs` `PageSummary`): adds `updated_ms: i64`, `pinned_ms: Option<i64>`, `held: u32`, `claimed: u32`. **Page view** (`PageView`): adds `updated_ms: i64`. Additive, so the socket snapshot, the socket page read and their readers keep working.
- **Owner status** (`model.rs`): `OwnerStatus { label: String, turn: Turn, last_hook_ms: Option<i64>, run_open: bool }`.
- **Browser reads:** `GET /api/pages` adds `sessions: {<session id>: OwnerStatus}` for the owners of listed pages; `GET /api/pages/{id}` adds `owner: OwnerStatus`. Neither ever carries `folder`, `config_dir` or M4's `path_env`.
- **Pin route:** `PUT /api/pages/{id}/pin`, body `{pinned: bool}` with `deny_unknown_fields` (a missing `pinned` is 422 `invalid_data: body`, an unknown field 422 `invalid_data: <field>`, as the delete route does), reply `{id, pinned_ms}`. Logs route, page id and the flag, never content: `tracing::info!(route = ROUTE, page = id.as_str(), pinned, "page pin set")`.
- **Label rule** (`sessions.rs` `session_label(folder: &str, id: &SessionId) -> String`): split the folder on `/`, drop empty components; if components `i`, `i+1`, `i+2` are `.claude`, `worktrees` and a name, and `i > 0`, the label is component `i-1`; else the last component; with none, the first 8 characters of the id. Cut to 64 characters at a char boundary. Pure function, no file system access.
- **Constants:** turn refresh `TURN_REFRESH_MS = 300_000` in `sessions.rs`; stale turn 30 min (the existing `STALE_TURN_MS`, mirrored in `web/src/agent/indicator.ts` as `STALE_TURN_MS = 1_800_000`, with a comment pointing at the Rust constant); toast life `TOAST_MS = 10_000`; `MAX_TOASTS = 3`; finder rows `FINDER_LIMIT = 50`; age display timer every 60 s.
- **Sorts** (`web/src/list/model.ts`): `changed` (by `updated_ms` desc, the default), `newest` (`created_ms` desc), `oldest` (`created_ms` asc), `title` (A to Z by `localeCompare` with `sensitivity: 'base'`); ties by id. Pinned first in every sort. Filters: `all`, `waiting` (id in `waiting`), `open` (not closed), `closed`. URL query keys `q`, `show`, `sort`; defaults are left out of the URL.
- **Matcher** (`web/src/find/match.ts`): normalise with `normalize('NFD')`, strip combining marks (`\p{M}`), lower-case; split the query on whitespace; a page matches when every word is a substring of `title + ' ' + id + ' ' + label`. An empty query matches all.
- **Ages** (`web/src/text/age.ts`): under 60 s "just now"; under 60 min "<n> min ago"; under 24 h "<n> h ago"; under 14 days "<n> d ago"; else m/d/yyyy. Whole numbers, rounded down.
- **UI copy** (our own wording):
  - Filter: All, Waiting, Open, Closed. Sort: Recently Changed, Newest, Oldest, A to Z. Search placeholder "Search pages". No match: "No pages match." with a Clear Search button.
  - Row badges: Waiting, Closed, Pinned. Row buttons: Pin, Unpin, Delete, each with `aria-label` "Pin <title>", "Unpin <title>", "Delete <title>".
  - Indicator words: Working, Running Unattended, Idle.
  - Made-by line: "By <label> · <indicator> · changed <age>". Header button: Message.
  - Held list: "<n> change(s) waiting" and Show Now.
  - Clear Closed: button "Clear Closed Pages"; heading "Clear closed pages?"; "These <n> pages will be deleted. This can't be undone." (for one, "This page will be deleted. This can't be undone."; for none, "None can be deleted now."); "Kept, because an answer hasn't reached its session yet:"; buttons Delete Pages and Cancel; result "Deleted <n> pages." (for one, "Deleted 1 page.") and "<title>: not deleted (<reason>)", where `answers_pending` reads "an answer hasn't reached its session yet" and anything else its code.
  - List controls' names: search box "Search pages", selects "Filter" and "Sort", the held list's group "Pages". A pin that fails: "Not pinned (<code>)" or "Not unpinned (<code>)" in the row.
  - Finder: placeholder "Find a page"; "No pages match."; hint "Up and Down to move, Enter to open, Esc to close". The dialog and its box are named "Find a page", the results list "Pages"; a waiting row shows the Waiting badge.
  - Toast: "Waiting on you" and the title; buttons Open and Dismiss, named "Open <title>" and "Dismiss <title>"; the toasts' region is named "Notifications".
  - Read error: "The page couldn't be read (<code>)." with Try Again.
- Clean room (CLAUDE.md): nothing from It's source, binary or repository; behaviour comes from `docs/reference/it-ux.md` only, in our own names and words.
- No polling; no absolute local paths in code, docs or commits; commits unsigned.

## Review Focus

1. **Nothing moves the screen.** No code path started by an event, a toast or a timer calls the router, `focus()`, `scrollIntoView`, `showModal` or `window.open`. The finder and confirm steps open only from a key or click handler.
2. **No answer lost by Clear Closed.** Only pages with `held == 0 && claimed == 0` in the listing are sent, each with `held_shown: 0`, so the service's existing check refuses any page that gained an answer since; the UI reports the refusal instead of retrying with a new count.
3. **No local paths in the browser.** The owner status is built from the folder in Rust and only the label leaves the service.
4. **Event correctness.** `SessionChanged` is sent only on an effective turn change, inside the hook's transaction, after commit; `PagePinned` only on a real pin change. Old `wait` and hook builds ignore unknown types.
5. **Migration.** `updated_ms` backfills from the current version, never leaves 0 on an existing page, and the migration is one-way like the others.
6. **The held list.** Rows don't move under the pointer, deleted rows can't be clicked, and leaving the list applies everything once.

## File Structure

| File | Change |
|---|---|
| `crates/ao-core/src/migrations/0005_list_fields.sql`, `crates/ao-core/src/db.rs` | Migration and registration |
| `crates/ao-core/src/events.rs` | `SessionChanged`, `PagePinned` |
| `crates/ao-core/src/model.rs` | Summary fields, `OwnerStatus` |
| `crates/ao-core/src/pages.rs` | `updated_ms` on publish and patch, `set_pinned`, summary columns |
| `crates/ao-core/src/sessions.rs` | `session_label`, `owner_statuses`, turn-change event in `record_hook` |
| `crates/agent-office/src/service/runner.rs` | `names_session` arms for the two new events |
| `crates/agent-office/src/service/browser_api.rs` | `sessions` and `owner` on the reads; pin route |
| `web/src/types.ts`, `web/src/api.ts`, `web/src/live.ts` | New fields and events; `PUT`; relevance |
| `web/src/list/model.ts`, `PageRow.vue`, `ListToolbar.vue`, `HeldList.vue`, `RowDelete.vue`, `ClearClosed.vue` | The list |
| `web/src/pages/deletePage.ts`, `web/src/pages/DeleteConfirm.vue`, `web/src/text/focus.ts` | Delete request and its outcome, shared by the header and rows; focus returns only when it was in the step or nowhere |
| `web/src/find/match.ts`, `web/src/find/Finder.vue` | Matcher and finder |
| `web/src/toast/toasts.ts`, `web/src/toast/Toasts.vue` | Toasts |
| `web/src/agent/indicator.ts`, `web/src/agent/AgentDot.vue`, `web/src/text/age.ts` | Indicator and ages |
| `web/src/views/PageList.vue`, `Waiting.vue`, `PageView.vue`, `web/src/pages/PageHeader.vue`, `web/src/answer/MessageBox.vue`, `web/src/App.vue`, `web/src/app.css` | Wiring and styles |
| `web/e2e/harness.ts`, `web/e2e/{list,finder,toast,agent,a11y}.spec.ts`, `web/e2e/delete.spec.ts` | Hook and pin helpers; end-to-end tests; a delete test checks for no live row |
| `web/package.json`, `web/pnpm-lock.yaml` | `@axe-core/playwright` (dev) |
| `README.md`, `docs/roadmap.md` | Status |

## Decisions

### D1. Owner Decisions (Decisions Page, 12/4/2026)

All eleven recommended picks were chosen, with no notes:

1. **Scope:** one change, `add-ux-polish`, built in task groups.
2. **Pins:** kept in the service (`pinned_ms` column, pin route, event).
3. **Age:** last change, the later of publish and state patch (`updated_ms` column).
4. **Owner label:** the repo name from the session's folder, worktrees mapped to their repo; the folder never reaches the browser; the short session id in the row's tooltip.
5. **Agent indicator:** Working or Idle from the turn, plus Running Unattended for an M4 run; no listening state.
6. **Toasts:** short-lived (10 s, paused on hover or focus), not for the open page or pages already waiting at load, at most three.
7. **List order:** held while the pointer or focus is inside; changes counted with Show Now; deleted rows greyed in place.
8. **Clear Closed Pages:** closed, unpinned, nothing Held or Claimed; skipped pages named.
9. **Search and finder:** title, id and repo label, matched in the browser; finder lists Waiting first, then by last change.
10. **Message box:** a Message button in the header that scrolls to and focuses it.
11. **Accessibility:** axe in the end-to-end suite (serious and critical fail), light and dark, plus a keyboard walk-through in acceptance.

Fixed by the owner's interview, not a choice: nothing an agent does moves the screen.

Two more, asked on the plan page (12/4/2026), both recommended picks:

12. **Waiting on You on the list page:** keep the section above All Pages, with the new rows; waiting pages show in both.
13. **Toast and M4's macOS notification:** both appear, with no extra wiring.

One more, asked after the hands-on check (12/5/2026), the recommended pick:

14. **Toast placement:** the bottom right of the window. At the top right a toast covered the page header's Delete button in a 1680-pixel window, and more of the header and list toolbar in narrower ones.

### D2. Store (Task Group 1)

```rust
impl Store {
    pub fn set_pinned(&self, id: &PageId, pinned: bool) -> Result<Option<i64>, Error>;
    pub fn owner_statuses(&self, ids: &[SessionId], now_ms: i64) -> Result<BTreeMap<SessionId, OwnerStatus>, Error>;
}
pub fn session_label(folder: &str, id: &SessionId) -> String;
```

- **Clock:** `publish`, `patch_state` and `set_pinned` read the store's own `now_ms()`, as `publish` does today; `owner_statuses` takes `now_ms`, as `session_status` does.
- **`updated_ms`:** `publish` sets it to the publish time in its page upsert (new page and new version); `patch_state` sets it in the same transaction as the state write. Take-over is a publish, so it sets it too. Answers and pins don't touch it.
- **`set_pinned`:** one write transaction: read `pinned_ms` or `NotFound`; if the state already matches, commit nothing and return it; else `UPDATE pages SET pinned_ms = ?` (now or NULL), emit `PagePinned`, commit.
- **Page view:** the page read adds `p.updated_ms`.
- **Summaries:** `page_summaries` adds `p.updated_ms`, `p.pinned_ms` and two correlated counts, `(SELECT count(*) FROM answers a WHERE a.page_id = p.id AND a.status = 'held')` and the same for `claimed`. `waiting_on_you` uses `page_summaries` and gets them too.
- **`record_hook`:** inside its existing transaction, read the row's `turn` and `last_hook_ms` before the upsert and apply the stale rule at `now_ms` (no row: idle); after the upsert, emit `SessionChanged` with the turn after the hook when the event sets a turn that differs, or when the turn after is busy and the hook falls in a different 5-minute window from the previous `last_hook_ms` (`prev.div_euclid(TURN_REFRESH_MS) != now_ms.div_euclid(TURN_REFRESH_MS)`), or there is no previous hook, so the browser's `last_hook_ms` never falls 30 minutes behind during a long turn. A window rule, not a gap rule, because `PostToolUse` fires after every tool call: in a long turn hooks arrive seconds apart, so "more than 5 minutes since the previous hook" would almost never hold. Any gap over 5 minutes crosses a window, so this covers the gap case, and sends at most one refresh per window per busy session. A `session_start` from compaction sets no turn; it emits only under the refresh rule.
- **M4's event readers** (`crates/agent-office/src/service/runner.rs`): `names_session` has no wildcard arm, so it gains `SessionChanged { session, .. } => Some(session)` (the session's turn changed, so the runner may re-check it) and `PagePinned` in the `None` arm. Neither event wakes the runner (`runner.rs` `wakes`) or the notifier (`notify.rs` `wakes`); both stay as they are, deliberately.
- **`owner_statuses`:** one query over `sessions` for the ids with an `EXISTS` sub-select on `runs` (`ended_ms IS NULL`); stale rule applied at `now_ms`; label from `session_label`. An id with no row gets the id label, `turn: idle`, `last_hook_ms: None`, `run_open: false`.

Interfaces: **Consumes** M1's write transaction and `tx.emit`, M4's `runs` (the table and its open-run meaning exist since M1). **Produces** the summary fields, `OwnerStatus`, `set_pinned`, `owner_statuses` and both events for group 2.

### D3. Browser API (Task Group 2)

- `list_pages`: inside the existing single store call, collect the distinct owners of the snapshot's pages and call `owner_statuses(&owners, now_ms)`; add `sessions` to `Listing`.
- `get_page`: inside its store call, add `owner` from `owner_statuses(&[page.session], now)`.
- `PUT /api/pages/{id}/pin`: `path_page_id`, `{pinned}` parsed with `deny_unknown_fields`, `set_pinned(id, pinned)`, reply `{id, pinned_ms}`, the log line from Global Constraints. Behind the existing layers.
- Clock for `owner_statuses`: the service's `store_thread::now_ms()`, as the hook route uses.

Interfaces: **Consumes** D2. **Produces** the reads and route the UI uses from group 3 on.

### D4. Web Data Layer (Task Group 3)

- `types.ts`: `PageSummary` gains `updated_ms`, `pinned_ms`, `held`, `claimed`; `PageView` gains `updated_ms`; `OwnerStatus`; `PageWithAnswers.owner`; `live.ts`: `Listing.sessions`; events `session_changed` and `page_pinned`.
- `api.ts`: `Method` accepts `PUT`; `types.ts` also has `Turn` and `PinReply`.
- `live.ts`: the listing re-reads on every event except `resync` (which re-reads every view anyway) and `setting_changed` (nothing in the list shows the setting), so `page_pinned`, `session_changed` and `run_changed` re-read it: rows show each pin and each owner's turn and open run. `usePage` treats `session_changed` for its page's session as relevant (the session from the last read) and ignores `page_pinned`.
- Pure modules with unit tests:
  - `find/match.ts`: `normalise(text)`, `matches(query, fields)`.
  - `list/model.ts`: `visibleRows(listing, {q, show, sort})`, `parseQuery(routeQuery)`, `toQuery(query)`, and `heldView(shown: PageSummary[], latest: Listing, query)` returning `{rows, changed, pendingCount}`. Rows keep the held order; each is `{id, gone, page}` with the latest summary, or the last shown summary and `gone: true` when the page is no longer listed, so a deleted row is drawn greyed in place. A row that only stops passing the query stays, live, until release. `changed` names, by id, the pages a release would add, remove or move (the fewest moves to the new order: rows outside one longest run already in order), under the current query; `pendingCount` is its length.
  - `text/age.ts`: `ageText(ms, now)`.
  - `agent/indicator.ts`: `indicatorState(owner, now)`, `nextChangeAt(owners, now)`, and one shared reactive clock, `useNow(owners?)`. Every caller shares one 60 s tick for ages and one `setTimeout` woken at `nextChangeAt` over the owners all callers passed, so every indicator and age reads the same `now`. A wake-up sets `now` to at least the moment it was set for, so a timer firing a little early still flips the indicator. `useNow` must be called inside a component or effect scope (it throws otherwise), and the clock stops when the last scope ends.
  - `toast/toasts.ts`: `ToastQueue(timers, onChange)` with an injected clock and timers: `onListing(waiting, pages, openPageId)` (the pages give titles and the `updated_ms` order), `pause(id)`, `resume(id)`, `dismiss(id)`, and `toasts`. The first call sets the baseline. Pause and resume are counted, so the pointer and focus each hold a toast and its countdown runs again only when both have left. A held toast never goes because of an agent: when its page stops waiting it is marked and goes when the last hold ends, and a newer toast replaces the oldest toast not held; if every other toast is held, the newer one shows anyway, over the cap, and the oldest unheld toasts go when a hold ends. Opening the page (the person's own move) and Dismiss take it away at once.

Interfaces: **Consumes** D3's shapes. **Produces** the modules groups 4–6 render.

### D5. Page List (Task Group 4)

- `PageList.vue` keeps its Waiting on You section above All Pages; both render `PageRow.vue` inside one `HeldList.vue` container. `Waiting.vue` uses `PageRow.vue` in its own `HeldList`.
- `ListToolbar.vue` (list view only, outside `HeldList`): search input, filter and sort selects, Clear Closed Pages. Controls write the URL query with `router.replace` (typing) or `router.push` (filter and sort), so back restores them.
- `HeldList.vue`: takes the listing and the current `{q, show, sort}`. The hold freezes only listing-driven changes: it holds while `pointerenter`…`pointerleave` or `focusin`…`focusout` to outside, and renders `heldView`; rows marked `gone` get a greyed class, their link and buttons get `aria-disabled` and do nothing, and they turn `inert` once focus is outside them (making a focused row inert would drop focus to the page body and end the hold). A query change re-runs `visibleRows` on the held listing at once. Its first line, inside the container and always taking its height, holds "<n> changes waiting", where `<n>` counts the distinct ids in every section's `changed` (a page in both sections counts once), and Show Now. Show Now, leaving, or a pin or delete made from one of its rows releases: it applies the latest listing. When the hold ends, pins and deletes not yet seen in a listing are forgotten, so they can't release a later hold. Focus is handled only when it was inside the container at the moment of release: then it goes to the same row's control with the same role (Pin and Unpin count as one) if that page is still listed, else to the container; otherwise the release never touches focus.
- `PageRow.vue`: one line; title `RouterLink` with full title in `aria-label`, type tag, Waiting or Closed, label (session id's first 8 characters in `title`), `AgentDot`, age, Pinned, and the Pin and Delete buttons.
- `RowDelete.vue`: opens `DeleteConfirm.vue` for one page, reading it with `usePage(id)` so counts follow live; sending goes through `pages/deletePage.ts`, which `PageView.vue` also uses (moved out of it unchanged); on success it closes and emits `acted {id, deleted: true}`; `HeldList` releases on the first listing value without that page, so the row goes, and focus, which returned inside the list, lands on the container.
- Pin: `PageRow` sends the `PUT`, then emits `acted {id, pinned}`. `HeldList` releases on the first listing value, the current one included, whose summary for `id` has `pinned_ms` non-null for a pin or null for an unpin (state, not position, so a pin that changed nothing still releases at once).
- `ClearClosed.vue`: a focused `role="alertdialog"` region like `DeleteConfirm`; computes the candidate and kept lists from the listing once, when it opens, so nothing an agent does moves the step or the rows below it; on confirm sends one `DELETE` each in order through `deletePage.ts` with `held_shown: 0`, skipping (and naming as changed) any page the latest listing shows reopened, republished (a new version) or pinned since; `not_found` counts as deleted; the result line takes focus only if focus was still in the step (or nowhere) when the last request finished.

Interfaces: **Consumes** D4. **Produces** nothing for later groups but `PageRow`'s `AgentDot` slot.

### D6. Finder (Task Group 5)

`Finder.vue` is a native `<dialog>` opened with `showModal()` from a `keydown` listener on `window` in `App.vue` (Meta-K or Ctrl-K, no Alt or Shift, `preventDefault`), ignored while the finder is already open. It remembers `document.activeElement` on open and restores it on close. The input drives `matches`; rows are ordered by `waiting` first, then `updated_ms` desc, limited to 50. The input is a `combobox` with `aria-controls` on a `listbox` and `aria-activedescendant` on the highlighted `option`. The highlight is kept as a page id, and the result order is frozen while the pointer is over the results (like `HeldList`, without a count line). Enter does `router.push` to the page and closes.

### D7. Toasts, Indicator, Header, Retry (Task Group 6)

- `Toasts.vue` in `App.vue`, fed by `ToastQueue` from the listing and the current route's page id; `role="status"` container with `aria-live="polite"`; fixed at the bottom right of the window, newest on top so an arriving toast never moves one under the pointer, clear of the header's buttons (moved from the top right by the owner's pick, D1 item 14). Open is a `RouterLink`.
- `AgentDot.vue`: a coloured dot plus its word (never colour alone), reading `useNow()`; the indicator uses `owner.run_open` everywhere, in rows and header.
- `PageHeader.vue`: made-by line from `page.owner` and `page.updated_ms`, and a Message button emitting `message`. The page view already re-reads on M4's `RunChanged` for its session, so `owner.run_open` follows the run.
- `MessageBox.vue` exposes `focus()`; `PageView.vue` handles `message` with `scrollIntoView({block: 'center'})` and `focus()`, started only by the click.
- `PageView.vue`: the read-error line gets Try Again, calling `reload()`.

### D8. Accessibility Pass (Task Group 7)

- Add `@axe-core/playwright` (dev). `web/e2e/a11y.spec.ts` opens each screen in a context with `bypassCSP: true` (axe injects its own script; CSP is asserted elsewhere, in `csp_header_is_exact_on_the_shell`), runs `new AxeBuilder({page}).analyze()` once with `colorScheme: 'light'` and once with `'dark'`, and fails on any violation with impact `serious` or `critical`.
- Fixes expected from the gap table: visible `:focus-visible` outline on every control, names on every button, muted text contrast in both schemes, `aria-current` on the active nav link, and confirm steps reachable and dismissable by keyboard. Each fix is listed in the group's commit.

### D9. Acceptance (Task Group 8)

A hands-on check against the installed service with the owner's yes for machine changes: back up the database, reinstall from this branch, then use the list, finder, pins, row delete, Clear Closed, toasts and indicator on real pages, and walk the list, a page and the finder by keyboard. Results under an "Acceptance" heading here.

## Assumptions

- M4 merged first, at schema version 4 with `0004_unattended.sql`, as group 0 confirmed.
- M4's page view re-reads on `RunChanged` for its own session (its run banner needs that); group 0 checks it, and if not, group 3 adds `run_changed` to `usePage`'s relevant events. The indicator reads only `owner.run_open`.
- `page_summaries` is the single place summaries are built, so `waiting_on_you` and the snapshot gain the fields together.
- A session's folder is recorded by its first hook or publish, so every page owner has a row; the id-label fallback covers a row that is missing anyway.

## Risks / Trade-offs

- [More events re-read the list] → `SessionChanged` fires twice per turn per session, plus once per 5 minutes in a long turn, and every listing tracker re-reads on it when the session owns a listed page (the branch review dropped re-reads for other sessions). One local read per change, under the stream leader's one connection; acceptable for one person's sessions.
- [Correlated counts in every summary] → two indexed `count(*)` sub-selects per page; the list is tens of pages. Revisit with a grouped join if it shows in the page-load test.
- [Two sessions in one repo share a label] → owner's pick; the row's tooltip carries the short session id.
- [Sibling worktrees keep their own folder name] → a worktree made beside the repo (such as `agent-office-add-unattended-reopen`) is labelled with that name, not the repo's; only `.claude/worktrees/<name>` folders map to their repo. Accepted: the name still reads as the repo plus the change.
- [The browser can read Idle up to 5 minutes early] → with the 5-minute refresh, a busy session's `last_hook_ms` in the browser can trail its real last hook by up to 5 minutes, so an agent that goes quiet near the 30-minute mark reads Idle in the browser a little before the service does. Accepted; not a bug.
- [A toast can cover buttons at the bottom right] → in a window narrower than about 1700 pixels, a toast can sit over a report page's sticky Comment button, and, with a page scrolled to its end, over Send Message or a confirm step there, until it goes (10 s) or is dismissed. Owner's pick over covering the header's buttons (D1 item 14).
- [Toast order] → toasts that start in one listing read are ordered by `updated_ms`, then id.
- [axe needs `bypassCSP`] → only in the a11y spec's own context; the CSP test still checks the real header.
- [A held list lags reality] → only while you point at it, and it says how many changes wait.
- [Clear Closed is several requests] → a refusal mid-way leaves the earlier deletes done; the result names what happened to each page, and nothing is retried with a new count.
- [Clear Closed checks a page's version only in the browser] → the service refuses only on answers, so a page an agent republishes in the moment between the tab's last listing read and that page's `DELETE` is still deleted (its agent can publish again). Accepted for one person; a version check on `DELETE` is left for later.
- [A session's label can lag] → `record_hook` updates the stored folder without an event when the turn doesn't change, so a label first taken from a publish can read the old folder until that session's next turn change. Accepted: the first prompt follows within moments.
- [Roadmap merge] → M4's branch edits the M4 row and this branch adds a row after it; group 0's merge may need the two rows kept by hand.
- [Schema version 5 is one-way] → back up first; rollback in Migration Plan.

## Deferred

- Full-text search over summaries and item names (owner decision 9).
- A Listening state for idle sessions with a `wait` connected (owner decision 5).
- A notifications tray; a bell with history.
- Phone layout beyond the current single column.
- Agent-app filter (only one agent app exists).
- Heading order inside page views: question, decision and draft cards use `h3`, which axe's `heading-order` rule (moderate) flags on the options page (found by the group 7 check).

## Migration Plan

`0005` adds two columns and backfills `updated_ms` from each page's current version (its publish time; state changes made before the upgrade don't count). One-way: an older build refuses a version-5 database. Back up first with `sqlite3 agent-office.sqlite ".backup agent-office.sqlite.pre-ux-backup"` (service stopped). To go back: stop the service and `.restore` the backup, or run `ALTER TABLE pages DROP COLUMN pinned_ms; ALTER TABLE pages DROP COLUMN updated_ms; PRAGMA user_version = 4;` through `sqlite3`, then reinstall the M4 build. Never copy the database file by hand while a `-wal` file is present.

## Open Questions

None. The thirteen decisions were answered on 12/4/2026, and the fourteenth on 12/5/2026 (D1).

**Plan approval:** the owner approved version p1 of the plan page on 12/4/2026, with no note. That approval covers implementing this change after M4 merges and archiving it on the branch once the branch review is clean. Pushing, opening or merging a PR, and reinstalling the service each need their own yes.

## Acceptance

Hands-on check, 12/4/2026 to 12/5/2026, on the installed service in the owner's browser, with test pages titled "UX Check Test …" published under session `ao-ux-check` and deleted afterwards.

- **Install (8.2):** service stopped, database backed up through SQLite to `agent-office.sqlite.pre-ux-backup` (integrity ok, version 4), release build installed from this branch with its notifier helper; the service runs, `PRAGMA user_version` is 5, and the existing page is listed.
- **Search, filter and sort:** search narrows both sections and goes into the URL; Closed with A to Z survives a reload; Back restores the previous view.
- **Pin:** the pinned page moves first, focus stays on its Unpin, and the list doesn't hold.
- **Row delete:** the confirm step opens under the row; after confirming, the URL stays on the list and focus goes to the list. Your own delete releases the hold, so your own deleted page never shows greyed.
- **Clear Closed Pages:** the step names two closed pages; a page closed while it was open doesn't join it; confirming deletes the two and keeps the third.
- **Toast:** shows while typing on another page, without taking focus, changing the text or moving the route, and goes after 10 seconds. At the top right it covered the header's Delete button by 8 pixels in a 1680-pixel window, so the owner moved toasts to the bottom right (D1 item 14).
- **Indicator:** a busy hook turns the made-by line and every row of that session to Working, live.
- **Finder:** Command-K over a page finds and opens another; Escape returns focus to the message box with its text kept.
- **Keyboard:** the list, a page and the finder are reachable by keyboard, with a visible focus ring on every control.
- **Review fix, live:** deleting the page whose Pin had keyboard focus keeps focus on that button, greys the row and holds the list; once focus leaves, the gone rows turn inert, and leaving the list applies the change.

## Review Record

| Round | Reviewer Lane | Result | Changes Made |
|---|---|---|---|
| 1 | Fresh plan reviewer (adversarial, read-only) over 6d126e2 | 4 material, 13 minor | The hold freezes only listing-driven changes: search, sort and filter apply at once, your own pin or delete releases it, and the count line with Show Now lives inside `HeldList` (so Waiting on You has it), with new requirement "What Releases the Hold" and scenario `own_pin_and_search_apply_while_held`; `SessionChanged` also fires for a busy hook more than 5 minutes after the last (`busy_hook_refreshes_after_five_minutes`), so a long turn never reads Idle; the Try Again test keeps reads failing and presses within 300 ms; `wait_ignores_session_and_pin_events` moved to group 2 with a real pin route. Minors: indicator uses `owner.run_open` only; one shared `useNow()` clock and stale timer; `Listing` is in `live.ts`; harness `hook()` sends `config_dir`; `page.clock` for ages; acceptance reads `PRAGMA user_version`; pin log keeps the flag and gets a scenario; Back's expected state named; toast order key; finder order frozen under the pointer; the no-move rule scoped for a deleted or closed open page; sibling-worktree labels noted in Risks; groups 5 and 6 at T2. |
| 2 | Same reviewer: confirmation pass over 4a5e79a | 2 material, 4 minor | A pin or delete from a row releases the hold on listing state (the pin's `pinned_ms` shown, or the page gone), not on a position the reply doesn't carry; a release moves focus only when focus was inside the list, so the search box keeps it (scenario extended). Minors: the Try Again test freezes the browser clock instead of racing the retry; 6.1 uses `page.clock`; the finder test checks the frozen order; Risks note that the browser can read Idle up to 5 minutes early. |
| 3 | Same reviewer: confirmation pass over 60a26fa | 0 material, 1 minor | The Try Again test pauses the browser clock with `page.clock.pauseAt` after `install`, since `install` alone keeps time running. No further material findings. |
| Group 0 | Fresh task reviewer over fc252a6 and e8e62d1 | 1 material, 2 minor | M4's `runner.rs` `names_session` matches every `Event` with no wildcard, so group 1 must add the two new events there: added to D2, the file table, the Ordering paragraph and task 1.2. Minors: Context, Ordering and Assumptions no longer call M4 planned. |
| Group 1 | Fresh task reviewer over 1921591, confirmation over a4da000 | 1 material, 4 minor | The 5-minute refresh measured the gap since the previous hook, but `PostToolUse` hooks arrive seconds apart, so a long turn would read Idle at minute 30; replaced by a window rule (a busy hook in a new 5-minute window refreshes), with no schema change. Minors: tests for the stale before-turn, an ended run and a bad owner id; step 8.1 adds a test for the v5→v4 rollback SQL. No further material findings. |
| Group 2 | Fresh task reviewer over 8357670 | 0 material, 2 minor | None needed: an unreachable `NotFound` on a missing owner row, and a bad stored owner id would fail the whole listing (publish has checked ids since M1). No further material findings. |
| Group 3 | Fresh task reviewer over 804b766, confirmation over 8576115 | 0 material, 4 minor | D4 rewritten to the shipped interfaces (the listing re-reads on owner and pin events; `heldView` takes the shown summaries, latest listing and query, and gone rows keep their last summary; `onListing` takes summaries; `useNow(owners?)`); the stale wake can't fire early; `useNow` needs a scope; a test comment. No further material findings. |
| Group 4 | Fresh task reviewer over ee6a396, confirmation over 1f9fe69 | 0 material, 5 minor | The waiting-changes count is per page (one new question page reads 1, not 2); pins and deletes never seen in a listing are forgotten when the hold ends, so they can't release a later hold; the Clear Closed result takes focus only if focus stayed in the step; refused results keyed by id; the count line stays in the accessibility tree. Added copy listed in Global Constraints. The page-load timing test misses its 200 ms p95 under a load average near 40, before and after this group. No further material findings. |
| Group 5 | Fresh task reviewer over f013353, confirmation over 808436d | 0 material, 4 minor | Hovered finder rows shade lighter than the highlight; a drag from the box onto the backdrop no longer closes the finder; "No pages match." sits in an always-present status line; a platform-independent check that Command-K's default is blocked. No further material findings. |
| Group 6 | Fresh task reviewer over 3f77565, confirmation over b73ea65 | 0 material, 5 minor | A toast under the pointer or focus never goes because of an agent (not evicted, and a page that stops waiting removes it only when the hold ends), in D4 and the Toast Lifetime requirement; the load-time toast test installs the clock first; the open-page-deleted test checks URL and focus; the flaky `delete_work_page_confirm_names_shared_rows` checks for no live row instead of counting inert links. Deferred to the group 8 hands-on check: whether a toast can appear over the page header's buttons, and whether seeing your own just-deleted page greyed in a held list reads oddly. No further material findings. |
| Group 7 | Fresh task reviewer over da64896 | 0 material, 2 minor | The page list and Waiting on You gained a hidden top-level heading (d519f31); heading order on question, decision and draft pages (axe "moderate") is left for later, listed under Deferred. No further material findings. |
| Branch, cycle 1 | Six fresh reviewers (T3 parallel review, full layered pass) over d61068b, plus one verifier | 2 material (both confirmed), 9 minor after merging | The rollback test read `design.md` by path, so archiving would stop the ao-core tests compiling (5 of 6): it now checks the README only, and 8.4 repoints the README and roadmap links and re-runs `cargo test`. A gone row went inert under keyboard focus, dropping focus to the body and ending the hold (2 of 6): it turns inert only once focus has left it. Minors: the Clear Closed step keeps its lists from when it opened and skips pages reopened, republished or pinned since (5 of 6); the listing ignores turn and run events of sessions that own no listed page (2 of 6); the README rollback names the lost change times and says to reload open tabs; the proposal and file table list every file; Risks record the remaining Clear Closed race and a lagging label; the PR text gives the toast cap's exception and lists `runner.rs`. Left for the hands-on check: whether a toast covers the page header's buttons. A fresh confirmation pass over 0ea773b found every finding fixed and one new minor: `aria-disabled` moved from the row to its link and buttons. No further material findings. |
