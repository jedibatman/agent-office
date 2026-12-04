# Design: Add Page Deletion

## Context

See `proposal.md` for why. Sources: the approved design `docs/specs/2026-12-03-agent-office-design.md` (answers are marked, not deleted; Security), the plain-language reference `docs/reference/it-backend-and-data.md` §4.8 and §5 (page deletion exists in It and is an owner-browser power; described behaviour only), the main specs in `openspec/specs/`, and the in-flight `add-claude-code-plugin` (M3) change, which this change follows.

**Shape of the change.** One store call, `delete_page`, does all the work in one write transaction on the store thread, then sends one `PageDeleted` event after commit. Two thin routes call it: the socket route for agents (as a session) and the browser route for the owner (as a person). The CLI command wraps the socket route. The UI already re-reads on events and already treats a 404 as "gone" (M2 cleared staged work on `not_found`), so the UI work is a Delete control, its confirm step, one more event type, and tying staged work to the page's creation time.

**Ordering.** M3 (`add-claude-code-plugin`, local branch `feat/add-claude-code-plugin`, acceptance pending on 12/4/2026) changes `cli/mod.rs`, `agent_api.rs`, `store_thread.rs`, adds migration `0002`, and adds the skill this change edits. This change is planned now and implemented after M3 merges: task group 0 merges `main` first. The `service-lifecycle` and `claude-code-plugin` deltas are written against the specs as they stand after M3 is archived.

## Goals / Non-Goals

**Goals:**
- An agent deletes its own finished pages with one command; the owner deletes any page from the browser.
- No Held or Claimed answer is ever lost unless the owner confirms discarding that many Held answers.
- Every open tab and stream learns of a delete at once, without polling.
- A reused id can't inherit the deleted page's answers, versions or staged work.

**Non-Goals:**
- Undo or a trash (owner decision: hard delete).
- Automatic cleanup of closed pages (owner decision: not in this change; see Deferred).
- Deleting several pages in one command, or a delete control in the page list.
- Any change to how answers are pruned, taken or set aside.

## Global Constraints

- **Errors:** three new variants in `ao_core::Error`: `NotOwner` (code `not_owner`), `Protected` (code `protected`) and `AnswersPending { held: u32, claimed: u32 }` (code `answers_pending`, detail `answers_pending: held=<n> claimed=<m>`). All three map to HTTP 409, so the CLI exits 3. `NotFound` (404) is reused for an unknown page.
- **Event:** `Event::PageDeleted { page: PageId, version: u32, session: SessionId }`, serialised as `{"type": "page_deleted", "page", "version", "session"}`, sent once, after commit. Answers removed with the page send no `AnswerChanged`.
- **Schema:** migration `crates/ao-core/src/migrations/0003_deleted_pages.sql` creates `deleted_pages (id TEXT PRIMARY KEY NOT NULL CHECK (same id rule as pages), last_version INTEGER NOT NULL CHECK (last_version >= 1), deleted_ms INTEGER NOT NULL) STRICT`. Schema version 3.
- **Routes:** socket `DELETE /pages/{id}`, body `{session: string, force?: bool}` (unknown fields refused), reply `{id, last_version}`. Browser `DELETE /api/pages/{id}`, body `{held_shown: u32}` (required; unknown fields refused), reply `{id, last_version, discarded}`. Both use the existing body limits and error shape.
- **CLI:** `agent-office delete <id> [--force]`, stdout `{"id", "last_version"}`; session from Context Discovery; bad id exits 2 before any request.
- **Logs:** a refusal logs route, page id and code through the existing `ApiError` path. A success logs one new INFO line: `tracing::info!(route = ROUTE, page = id.as_str(), "page deleted")` on the socket, and the same with `discarded = n` on the browser route, matching the existing log calls. Never titles, data or answer text.
- **UI copy:** the confirm step says "Delete this page? This can't be undone."; with one Held answer, "1 answer, message or comment hasn't reached the session yet. It'll be discarded.", and with more, "<n> answers, messages or comments haven't reached the session yet. They'll be discarded."; on a work page, "Other sessions write rows on this page."; while Claimed, "An answer is being delivered. Try again in a moment."; the gone notice reads "This page was deleted, or never existed." with a link "Back to pages".
- Clean room (CLAUDE.md): nothing from It's source, binary or repository; our own names and wording.
- No polling anywhere; no absolute local paths in code, docs or commits; commits unsigned.

## Review Focus

1. **No answer lost silently.** The Held and Claimed counts are read in the same transaction as the deletes, and a person delete discards only when the count shown equals the count found.
2. **Atomicity.** A refusal at any step writes nothing and sends no event; the event goes out only after commit.
3. **Id reuse.** Republishing a deleted id continues numbering, so stale answers, messages, staged work and the outbox can't land on the new page.
4. **Authorization.** `NotOwner` and `Protected` apply only to sessions; the browser route is person-only and behind the same guards as every `/api` route (Host, Origin, `X-Agent-Office: 1`, cookie), so a foreign site can't send it.
5. **Compatibility.** Older `wait` and M3 hook builds ignore event types they don't know (checked: `wait` matches only `answer_changed` and `resync`).

## File Structure

| File | Change |
|---|---|
| `crates/ao-core/src/migrations/0003_deleted_pages.sql` | New table |
| `crates/ao-core/src/db.rs` | Register migration 3 |
| `crates/ao-core/src/error.rs` | Three variants, codes, Display |
| `crates/ao-core/src/events.rs` | `PageDeleted` |
| `crates/ao-core/src/model.rs` | `DeleteBy`, `Deleted` |
| `crates/ao-core/src/pages.rs` | `delete_page`; `publish` reads and clears `deleted_pages` |
| `crates/agent-office/src/service/agent_api.rs` | Socket route; status mapping for the new errors |
| `crates/agent-office/src/service/browser_api.rs` | Browser route |
| `crates/agent-office/src/cli/delete.rs`, `cli/mod.rs` | `delete` command |
| `web/src/types.ts`, `web/src/api.ts` | `page_deleted` event; `DELETE` with a body |
| `web/src/live.ts` | Page view treats `page_deleted` as relevant |
| `web/src/answer/types.ts`, `web/src/answer/staged.ts`, `web/src/answer/carry.ts` | `created` on the staged record, kept through carry-over |
| `web/e2e/harness.ts` | `holdStore` helper |
| `web/src/pages/PageHeader.vue`, `web/src/pages/DeleteConfirm.vue`, `web/src/views/PageView.vue` | Control, confirm step, gone notice |
| `plugin/skills/agent-office/SKILL.md`, `crates/agent-office/tests/plugin_files.rs` | Skill learns `delete` |
| `README.md`, `docs/roadmap.md` | Command list, status |

## Decisions

### D1. Owner Decisions (Decisions Page, 12/4/2026)

All six recommended picks were chosen, with no notes:

1. **Undelivered answers:** an agent's delete is refused while answers are Held or Claimed; the owner in the browser sees the Held count and confirms discarding them; a Claimed answer refuses every delete for the moment it takes to deliver.
2. **Removal:** hard delete. The page, versions, state and all its answers go; only an id-and-last-version record stays.
3. **Reusing a deleted id:** keep counting versions from the deleted page's last version.
4. **Who may delete:** over the socket, only the owning session; in the browser, the owner may delete any page, from a Delete control in the page header with a confirm step.
5. **Work pages:** an agent needs `--force`; the browser confirm says other sessions write rows there.
6. **Automatic cleanup of closed pages:** not in this change.

### D2. Store (Task Group 1)

```rust
pub enum DeleteBy {
    Session { session: SessionId, force: bool },
    Person { held_shown: u32 },
}
pub struct Deleted { pub id: PageId, pub last_version: u32, pub discarded: u32 }
impl Store { pub fn delete_page(&self, id: &PageId, by: DeleteBy) -> Result<Deleted, Error>; }
```

In one write transaction, in this order, returning at the first refusal (the transaction is dropped, so nothing is written and no event queued):
1. Read the page's type, owner and current version, or `NotFound`.
2. `Session`: owner differs → `NotOwner`; type is work and not `force` → `Protected`.
3. Count the page's answers by status: `held`, `claimed`.
4. `claimed > 0` → `AnswersPending{held, claimed}`.
5. `Session` and `held > 0` → `AnswersPending`. `Person` and `held != held_shown` → `AnswersPending`.
6. `DELETE FROM answers WHERE page_id`, then `page_versions`, `page_state`, `pages`; `INSERT OR REPLACE INTO deleted_pages (id, last_version, deleted_ms)`.
7. Queue `PageDeleted { page, version: current, session: owner }`; commit. `discarded` is `held` for a person, 0 for a session.

`publish`, when no page row exists: read `deleted_pages.last_version` for the id; the first version is that plus one, else 1; delete the record in the same transaction. The `INSERT INTO pages` uses that version for `current_version` and, with `--request-unattended`, for `unattended_requested_version` (today it hard-codes 1).

Store tests drive Claimed answers with claim, ack and release only; they don't simulate lease expiry, and `delete_page` takes no clock.

Messages and comments for a version that no longer exists already fail with `VersionGone`, and `Answer`s for any version but the current one fail with `StaleVersion`, so the continued numbering is what makes old submissions harmless; no new submit rule is needed.

Interfaces: **Consumes** the M1 write transaction and `tx.emit`. **Produces** `delete_page`, `DeleteBy`, `Deleted`, the three errors and `PageDeleted` for groups 2–4.

### D3. Socket Route and CLI (Task Group 2)

- `DELETE /pages/{id}` parses the id with the existing `path_page_id` (undecodable → 422 `invalid_data: id`), the body as `{session, force}` with `deny_unknown_fields`, checks the session with `SessionId::parse`, then calls `delete_page(id, DeleteBy::Session{..})`.
- `agent-office delete <id> [--force]` (`cli/delete.rs`): parses the id with `PageId::parse` (exit 2 before any request), sends the request with the session from Context Discovery, prints the reply line. Refusals use the existing exit-3 path.

Interfaces: **Consumes** D2. **Produces** the socket route used by the CLI, the skill and the acceptance check.

### D4. Browser Route (Task Group 3)

`DELETE /api/pages/{id}` sits in `browser_api.rs` behind the existing layers (Host, Origin, header, cookie), parses `{held_shown}` with `deny_unknown_fields`, and calls `delete_page(id, DeleteBy::Person{held_shown})`. Reply `{id, last_version, discarded}`.

Interfaces: **Consumes** D2. **Produces** the route group 4 calls.

### D5. Browser UI (Task Group 4)

- `types.ts`: add `{type: 'page_deleted', page, version, session}` to the event union. `api.ts`: `request` accepts `DELETE` with a JSON body.
- `live.ts`: `usePage`'s relevant filter adds `page_deleted` for its page, so the tracker re-reads and gets `not_found`. The listing already re-reads on any event but `resync`.
- `PageView.vue`: on `not_found`, show the gone notice and link (copy in Global Constraints), and clear staged work both in storage (M2 already does this) and in memory: set `stagedFor` to `undefined` and reset `staged`, `marks` and `earlierEdits`, so a re-created page under the same id loads fresh instead of carrying over the old work. The page watcher also reloads staged work when `staged.created !== undefined && staged.created !== p.created_ms`, for the case where the delete and the republish land within one read and the tab never sees `not_found`. `answer/carry.ts`: `carryOver` keeps `created`, or every later update would reload. The outbox already settles a 4xx without retrying.
- `PageHeader.vue`: a Delete button emits `delete`. `DeleteConfirm.vue`: a focused region (`role="alertdialog"`, labelled by its heading) with the copy from Global Constraints, Cancel and Delete. Counts come from `page.answers` (status `held` and `claimed`), which update live as answer events re-read the page. Delete is disabled while `claimed > 0` or a delete is in flight. On success: `clearStaged(id)` and `router.push` to the list. On `answers_pending`: re-read the page and keep the confirm step open with the new counts.
- `answer/types.ts` and `answer/staged.ts`: `Staged` gains `created?: number` (the page's `created_ms`), and `fresh` takes it. `loadStaged(pageId, created: number)` returns nothing when the stored `created` is present and differs, and the record is replaced on the next save; a record without `created` (from M2) restores as before.
- The stale-count e2e round adds `holdStore(svc, ms)` to `web/e2e/harness.ts`, calling the debug-build socket route `/test-hooks/hold-store` with `{ms}`. The store runs calls in order, so the test holds the store for about 3000 ms (under the CLI's 10 s timeout), sends the message with a direct socket request from the harness (not the CLI helper, which starts a separate process) without awaiting it, waits about 300 ms, then confirms: the message commits first and the delete, carrying the old count, is refused. The unsent-submit test aborts `**/api/pages/*/answers` with Playwright's `page.route`, deletes over the socket with the harness's CLI helper, then unroutes.

Interfaces: **Consumes** D4 and `PageDeleted`. **Produces** nothing for later groups.

### D6. Skill and Docs (Task Group 5)

The skill gains a short "Remove Pages When Done" section: once you have acted on a page and closed it with its result, delete it with `agent-office delete <id>`; if the delete says `answers_pending`, run `agent-office take`, act on each answer (replying on the page if it asks for one), and only then delete; `--force` only for a work page your own task made; the owner can delete any page from the browser. README lists the command; the roadmap row moves to Done at archive.

### D7. Acceptance (Task Group 6)

A hands-on check against the installed service, with the owner's yes for the machine changes: back up the database through SQLite, reinstall from this branch, delete the two leftover test pages (`m2-manual-check`, `manual-check-options`) from the browser, and run the CLI path from a plain terminal with `--session ao-delete-check`, so no plugin hook takes the answer before `delete` runs. Results go under an "Acceptance" heading here.

## Assumptions

- M3 merges before implementation starts and leaves the schema at version 2 with `0002_session_turns.sql`; if M3 changes its migration number, migration `0003` here is renumbered to follow it.
- The leftover test pages have no Held or Claimed answers (both were answered and taken, or never answered); if one does, the browser confirm shows it and discarding it is the point of the check.
- A page view's `answers` list includes every answer status, as M2's `GET /api/pages/{id}` already returns.

## Risks / Trade-offs

- [Hard delete has no undo] → owner decision; the confirm step says so, and agents can't discard Held answers.
- [A Held answer arrives between the confirm step and the click] → the count shown is sent and checked in the same transaction as the delete; a mismatch refuses and the UI shows the new count.
- [`deleted_pages` grows by one row per deleted id, forever] → one short row per id; ids are reused, which replaces the row. Pruning it is listed under Deferred.
- [An agent cleans up a page another session took over] → `NotOwner`; the new owner or the person deletes it.
- [The person's check is a count, not the answers themselves] → if, while the confirm step is open, the owning session takes a Held answer and a new one arrives, the count still matches and the new answer is discarded unseen. The confirm step shows only a count, so sending answer ids would not show the owner more; accepted as the owner's decision 1 carried out.
- [State revisions restart at 1 on a reused id] → version numbering continues, but `page_state.revision` does not, so a state patch guarded with `if_revision` and aimed at the deleted page could apply to the new one once its revision reaches the same number. Agents write state only to their own pages, and an unguarded patch already lands on any page with that id; accepted.
- [Schema version 3 is one-way] → same handling as M3: back up first, and the rollback in Migration Plan.
- [M4: a person delete during an owner's unattended run] → Claimed answers refuse the delete, but Held answers the run was resumed for are discarded once you confirm, and `runs.answer_ids_json` keeps ids that no longer exist. M4's runner must treat a missing answer or page as done, not as a failure; recorded here as an M4 input.

## Deferred

- Automatic deletion of closed pages after some days (owner decision 6).
- A delete control in the page list, and deleting several pages at once.
- Pruning old `deleted_pages` rows.
- A read-only "was deleted" distinction in `GET /pages/{id}` (today both say `not_found`).

## Migration Plan

`0003` adds an empty `deleted_pages` table; existing pages are untouched. The upgrade is one-way: an older build refuses a version-3 database ("database schema is newer than this build"). To go back: stop the service and restore the SQLite backup taken in task 6.1 (`.restore`), or run `DROP TABLE deleted_pages; PRAGMA user_version = 2;` through `sqlite3`. That second way loses version continuity: the older build publishes a deleted id again at version 1, and since it ignores creation times, staged work left in a browser that never saw the delete can be restored onto the new page if the versions match. Never copy the database file by hand while a `-wal` file is present.

## Open Questions

None. The six decisions were answered on 12/4/2026 (D1).

**Plan approval:** the owner approved version p1 of the plan page on 12/4/2026, with no note. That approval covers implementing this change after M3 merges and archiving it on the branch once the branch review is clean.

## Acceptance

Run on 12/4/2026 against the service on the Mac, with the owner's yes (given on an It page):

- **Reinstall (6.1):** stopped the M3 service with `service uninstall` and backed the database up through SQLite to `agent-office.sqlite.m3-backup`. The backup passed `integrity_check`, at schema version 2 with 3 pages, and the M2 backup was left alone. Then installed a release build of `feat/add-page-delete` at 5beb100 with `service install`. Read back: `service status` running, schema version 3, all three existing pages listed in the browser.
- **Browser deletes (6.2):** deleted `m2-manual-check` and `manual-check-options` from the page header, with a second tab open on the page list. Each confirm step showed "This can't be undone." and no Held line; both pages had 0 Held answers (one taken answer each). Both pages left the list in both tabs at once. The service logged `page deleted route="api_delete_page" … discarded=0` twice, and `deleted_pages` holds both at last version 1.
- **CLI path (6.2):** from a folder outside the repo with no plugin hooks, using `--session ao-delete-check`, published "Test: Delete Check" (`ao-delete-check`, version 1) and answered it in the browser (Held). `agent-office delete` exited 3 with `answers_pending: held=1 claimed=0`. `agent-office take` returned the person-made answer. `agent-office delete` then printed `{"id":"ao-delete-check","last_version":1}`. The tab still open on the page showed "This page was deleted, or never existed.", and the other tab's list dropped it.
- **Left behind:** no test pages. `m3-accept` (M3's own check page) is the only page left. The browser session paired for this check was removed from `browser_sessions`; the owner's Chrome pairing is kept.

## Review Record

| Round | Reviewer Lane | Result | Changes Made |
|---|---|---|---|
| 1 | Fresh plan reviewer (adversarial, read-only) | 5 material, 11 minor | Error-variant matches fixed in group 1 (`status_for`, `sample_of_every_variant`, `error_codes_are_stable` in `ao-core/tests/db.rs`); open tab clears staged work in memory and compares creation time, with a new scenario; skill says act on each answer before deleting; success log lines defined and tested on both routes; store tests use claim, ack and release only. Minors: `loadStaged` signature and `Staged.created`; unit tests named; hold-store mechanism for the stale-count test; confirm copy no longer says "you sent"; acceptance CLI path runs without hooks; scenarios for runs kept, unknown or missing body fields, unsent submit, "can't be undone", `DELETE /api/pages` 404 and missing Origin; M4 interplay in Risks. |
| 2 | Same reviewer: confirmation pass over 20e892a | 2 material, 3 minor | Stale-count e2e order fixed (hold, submit, then confirm; FIFO store) with a new `holdStore` harness helper; `carryOver` keeps `created` and the reload only fires on a known, different creation time. Minors: unsent-submit test aborts the request with `page.route` instead of an unreachable service; log calls use `route = ROUTE, page = id.as_str()`; missing `held_shown` detail is `invalid_data: body`. |
| 3 | Same reviewer: confirmation pass over 1d0f4d4 | 0 material, 1 minor | Stale-count round sends the message with a direct socket request, waits about 300 ms, and holds the store about 3000 ms. No further material findings. |
| Impl | Lead, during group 3 | 1 plan wording fix | The browser delete reports an unknown body field by its name (`invalid_data: extra`), like every other route, instead of rewriting it to `body`; the browser-api scenario now says so, and the route-only rewrite helper was removed. |
| Impl | Lead, groups 4 and 5 | 0 material plan changes | `web/e2e/harness.ts` `env()` now applies `extra` after stripping the test-hooks variable, so a test can turn the hooks on (before, it couldn't). Staged records saved before this change are tagged with the page's creation time on load. `MessageBox` and `ReportView` are keyed by the page's creation time, so a re-created page starts them afresh. The confirm step returns focus to the Delete button, closes on Escape, and shows "The page wasn't deleted (<code>)." for other failures, or "The delete may not have gone through. Try again in a moment." when the service didn't reply. Singular and plural copy for the Held count. |
| Branch | 6 parallel reviewers (T3 grid) over a74a1fd | 0 material, 20 minor (deduplicated: 11) | A confirm step left open closes when the page is re-created; skill: deleting your own page is cleanup, `claimed` in the detail means the hooks are delivering, `not_found` means the user deleted it; Risks: the person check is a count, state revisions restart; rollback note on version continuity; section name and Impact list corrected; Impl row above. No verifier pass: no material findings. |
| Branch confirm | Fresh reviewer: confirmation pass over 7a2a599 | 0 material, 3 minor | The confirm-step reset moved to its own watcher on the page's id and creation time, so it covers every page type; its e2e test holds the tab's re-read until the page is back, so it fails without the fix; `app.css` added to Impact. |
