# Proposal: Add Page Deletion

## Why

Agent Office can only close a page (`agent-office state` with `closed: true`). Nothing removes one, so finished decision pages and test pages stay in the page list forever. The owner asked (12/4/2026) that every task clean up the pages it published, and two leftover test pages from the M1 and M2 manual checks can't be removed today.

**Goal:** an agent can delete the pages its session owns, and the owner can delete any page from the browser, without ever silently losing an answer that hasn't reached its session.

## What Changes

- **Store.** `delete_page` removes a page, its versions, its state and its answers in one transaction, and records the id with its last version in a new `deleted_pages` table (migration `0003`). Publishing that id again continues from that version (v4 deleted, the new page is v5), so anything left from the old page is refused as stale.
- **Rules.** A session deletes only its own pages (`not_owner`), needs `--force` for a work page (`protected`), and is refused while any answer is Held or Claimed (`answers_pending`). A person in the browser can delete any page; its Held answers are discarded with it if their count still matches what the confirm step showed, but a Claimed answer, or a Held count that changed since the confirm step, refuses the delete.
- **Events.** A new `PageDeleted {page, version, session}` event after commit. Open tabs re-read, show a "deleted" notice and drop staged work; page lists drop the page live.
- **Routes and CLI.** Socket `DELETE /pages/{id}` with `{session, force?}`; `agent-office delete <id> [--force]`; browser `DELETE /api/pages/{id}` with `{held_shown}`.
- **UI.** A Delete control in every page header with a confirm step that names undelivered answers and, on work pages, the shared rows. Staged work now records the page's creation time and is not restored onto a re-created page.
- **Skill.** The M3 agent-office skill learns `delete` and the cleanup rule.

## Capabilities

### New Capabilities

None on `main`; `claude-code-plugin` exists once M3 is archived, and this change adds one requirement to it.

### Modified Capabilities

- `page-store`: page deletion, who may delete, version numbering for deleted ids.
- `answers`: undelivered answers block or are confirmed by a delete.
- `agent-socket-api`: `DELETE /pages/{id}`; three new error codes and their status.
- `cli`: the `delete` command.
- `browser-api`: `DELETE /api/pages/{id}`.
- `browser-ui`: the Delete control and confirm step, the deleted notice, staged work tied to the page's creation time.
- `live-updates`: the `PageDeleted` event.
- `service-lifecycle`: schema version 3.
- `claude-code-plugin` (from M3): the skill covers removing pages.

## Impact

- **New code:** `crates/ao-core/src/migrations/0003_deleted_pages.sql`; `crates/agent-office/src/cli/delete.rs`; `web/e2e/delete.spec.ts`; `web/src/pages/DeleteConfirm.vue`.
- **Changed code:** `crates/ao-core/src/{pages.rs,error.rs,events.rs,model.rs,db.rs}`, `crates/agent-office/src/service/{agent_api.rs,browser_api.rs}`, `crates/agent-office/src/cli/mod.rs`, `web/src/{types.ts,live.ts,api.ts}`, `web/src/answer/{types.ts,staged.ts,carry.ts}`, `web/e2e/harness.ts`, `web/src/pages/PageHeader.vue`, `web/src/views/PageView.vue`, `web/src/app.css`, `plugin/skills/agent-office/SKILL.md`, `crates/agent-office/tests/plugin_files.rs`, `README.md`, `docs/roadmap.md`.
- **Schema:** version 3, one new table. One-way like M3's upgrade (see `design.md`, Migration Plan).
- **Ordering:** lands after `add-claude-code-plugin` (M3), which changes the same CLI, socket and schema files and adds the skill this change edits. Implementation starts by merging `main` once M3 is in.
- **Dependencies:** none new.
