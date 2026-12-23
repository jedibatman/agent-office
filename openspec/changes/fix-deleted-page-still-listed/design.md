## Context

Every tab keeps one copy of the page list (`useListing` in `web/src/live.ts`), read again when an event says something changed. After a delete from the page header, `PageView.vue` goes to the list as soon as the service answers. Two things then race:

1. The list opens, drawn from the copy the tab already has, which still holds the deleted page.
2. The `page_deleted` event arrives and the list is read again.

When the read wins, the page is never drawn. When the list wins, what happens next depends on the pointer. It is still where the confirm button was, which is now over a row, so the table holds its rows still (The List Holds Still Under the Pointer). The read that follows can only grey the row and count it as waiting. The hold lets your own deletes through at once, but only those made from the list's own rows.

**Evidence** (12/23/2026, on `main` at `ec545267`):

| Pointer After Confirming | Listing Read | Deleted Page |
|---|---|---|
| Stays on a row | Held back 300 ms | Stays listed, "1 change waiting" |
| Stays on a row | Not held back | Never seen |
| Moved off the list | Held back 300 ms | Goes when the read arrives |
| Moved off the list | Not held back | Never seen |

With six runners at once the test failed 14 of 120 runs. All 14 failed on the same check, and all 14 page snapshots show the greyed page and "1 change waiting".

## Goals / Non-Goals

**Goals:** the list you land on after deleting a page from its header never shows that page, whatever the timing.

**Non-Goals:** changing when the list holds or releases; changing deletes made from a row or by Clear Closed Pages.

## Decisions

- **D1 (owner, 12/23/2026): the deleted page is never on the list you land on.** Passed over: letting the list open with it and dropping it at the next read, which moves the rows below it up under the pointer; and changing only the test, which leaves the fault in the app.
- **D2: the tab drops the page from its own copy of the list when the service confirms the delete.** `dropDeleted(id, lastVersion)` in `live.ts` does it before `PageView.vue` leaves for the list. Waiting for a fresh read before leaving was passed over: it makes every delete slower, and a failed read would leave you on a deleted page.
- **D3: a listing read from before the delete can't bring the page back.** One may be on its way when you confirm. Listings are filtered by the id and the last version the delete reply names. A page published again under that id has a higher version (Deleted Ids Keep Counting Versions), so it is listed. The tab forgets the entry at the first listing without the deleted page: listing reads come one at a time, so none after it is older.

## Risks / Trade-offs

- Other tabs still learn of the delete from the event, and a tab whose pointer rests on its list greys the row, as it does for any page deleted elsewhere. The same goes for a list you open yourself, with Back say, before the service has answered.
- If the listing read that follows the delete comes back before the delete's own reply, the entry stays until the next listing. Were the store swapped for an older one in between, the page would stay hidden until a reload. Nothing in Agent Office restores a store, so this is left.

## Review Record

| Round | Reviewer | Material Findings | Outcome |
|---|---|---|---|
| Branch, T1 | Fresh reviewer over the build commit | None; 4 minor | The spec sentence covers the list the UI goes to; two risks written down; the browser test's late read carries a new title, so its check waits for that read; `flows.md` and `live.ts` name the exception to reading again. Clearing entries on a restart was left out (Risks) |
| Confirmation | The same reviewer over the review fixes | None; 1 minor | The record says which version of the browser test its counts are for |

## Validation Record

12/23/2026, on this branch. The full run was on the build commit. After it, the review fixes changed one browser test, a comment in `live.ts` and docs; the types, unit tests and the delete, list and live browser tests were run again on them.

| Check | Result |
|---|---|
| `delete_page_from_header_with_confirm`, 240 runs, six runners at once | 240 passed (before the change: 14 of 120 failed) |
| `deleted_page_is_gone_from_the_list_you_land_on` | Fails 5 of 5 runs with `PageView.vue` as on `main`; 40 of 40 pass with the change (both on the test as it stands after the review fixes) |
| `pnpm --dir web typecheck` | No errors |
| `pnpm --dir web test` | 465 passed |
| `pnpm --dir web build`, `cargo build` | Built |
| `cargo test` | 956 passed, none failed |
| `swift test --package-path macos/notifier` | Passed |
| `pnpm --dir web e2e` | 394 passed, none failed |
| `pnpm --dir web design:lint` | 0 errors |
| `sh scripts/release/test.sh`, `sh scripts/release/notices.sh --check`, `sh scripts/docs/test.sh` | Passed |
| `sh scripts/docs/check-links.sh` | No broken links |
| `openspec validate --all --strict` | 20 passed |
