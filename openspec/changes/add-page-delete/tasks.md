# Tasks: Add Page Deletion

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Rust tests use a temporary home and port 0. Playwright tests start their own service through `web/e2e/harness.ts`. See `design.md` for interfaces and decisions. Groups run in order; each ends with its own tests passing.

"The e2e steps" means, from the repo root: `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test` and `pnpm --dir web e2e`.

## 0. Bring In M3

Review tier: T0 (a merge with no new code).

- [x] 0.1 Verify `add-claude-code-plugin` is merged into `origin/main` and archived (`openspec/specs/claude-code-plugin/spec.md` exists there); if not, stop: this change waits for it
- [x] 0.2 Merge `origin/main` into `feat/add-page-delete` with one merge commit; verify `openspec validate add-page-delete --strict` and `openspec validate --all --strict` pass, and that the newest migration on `main` is `0002_session_turns.sql` (otherwise renumber this change's migration to follow it and say so in `design.md`)
- [x] 0.3 Run `cargo test --workspace`; expect PASS (baseline)

## 1. Store: Delete, Deleted Ids and the Event

Review tier: T3 (schema migration and permanent removal of data, including your answers).

- [x] 1.1 Write the failing tests. In `crates/ao-core/tests/pages.rs`: `delete_removes_page_versions_state_and_answers`, `delete_unknown_page_is_not_found`, `refused_delete_changes_nothing` (one case per refusal: `NotOwner`, `Protected`, `AnswersPending` for a session with Held, for a Claimed answer, and for a person's wrong count; each asserts the page, versions, state, answers and `deleted_pages` are unchanged and no event arrives), `delete_by_other_session_is_not_owner`, `delete_work_page_needs_force`, `person_delete_ignores_owner_and_work_protection`, `republish_after_delete_continues_numbering`, `create_only_after_delete_succeeds`, `answer_for_deleted_page_version_is_stale_after_republish`, and extend `publish_new_page_is_version_1_with_seeded_state` with a never-deleted id. In `crates/ao-core/tests/answers.rs`: `delete_refused_while_answer_claimed`, `session_delete_refused_while_answer_held`, `person_delete_discards_exactly_the_held_answers_shown`, `person_delete_with_stale_held_count_is_refused`. In `crates/ao-core/tests/events.rs`: `delete_emits_page_deleted_after_commit`. In `crates/ao-core/tests/db.rs`: `migration_0003_adds_deleted_pages`; extend `sample_of_every_variant` (now 18 variants) and `error_codes_are_stable` with `NotOwner`, `Protected` and `AnswersPending`; and update `open_creates_schema_v1`, `migration_0002_adds_turn_columns` and `open_is_idempotent` to expect version 3 and the `deleted_pages` table. Run `cargo test -p ao-core` and expect FAIL
- [x] 1.2 Add `crates/ao-core/src/migrations/0003_deleted_pages.sql` and register it in `crates/ao-core/src/db.rs`; add `NotOwner`, `Protected` and `AnswersPending` to `crates/ao-core/src/error.rs` with codes and Display per Global Constraints; add `Event::PageDeleted` to `crates/ao-core/src/events.rs`; add `DeleteBy` and `Deleted` to `crates/ao-core/src/model.rs`; implement `delete_page` and the `publish` change in `crates/ao-core/src/pages.rs` per `design.md` D2; map the three new variants to 409 in `status_for` in `crates/agent-office/src/service/agent_api.rs` so the workspace still compiles; verify `cargo test -p ao-core` and `cargo build --workspace` pass
- [x] 1.3 Run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [x] 1.4 Commit "Delete pages in the store and keep counting versions for deleted ids"

## 2. Socket Route and Delete Command

Review tier: T2 (a new authenticated route and CLI command that remove data).

- [x] 2.1 Write the failing tests. In `crates/agent-office/tests/service.rs`: `delete_page_over_socket`, `delete_refusals_over_socket`, `delete_logs_ids_and_codes_only`; extend `error_codes_map_to_http_status` with the three new variants, and `undecodable_page_id_is_json_invalid_data` with `DELETE /pages/%FF`. In `crates/agent-office/tests/cli.rs`: `delete_prints_id_and_last_version`, `delete_with_held_answer_exits_3`, `delete_work_page_without_force_exits_3`, `delete_bad_page_id_exits_2`. Run `cargo test -p agent-office --test service --test cli` and expect FAIL
- [x] 2.2 Add the `DELETE /pages/{id}` route and its success log line in `crates/agent-office/src/service/agent_api.rs` per `design.md` D3 and Global Constraints; add `crates/agent-office/src/cli/delete.rs` and register `Delete` in `crates/agent-office/src/cli/mod.rs`; verify `cargo test -p agent-office --test service --test cli` passes
- [x] 2.3 Run clippy and fmt as in 1.3; expect PASS
- [x] 2.4 Commit "Add the socket delete route and the delete command"

## 3. Browser Delete Route

Review tier: T3 (a browser route that discards your undelivered answers; reachable only through the browser-access guards).

- [x] 3.1 Write the failing tests in `crates/agent-office/tests/browser_api.rs`: `api_delete_page_as_person`, `api_delete_with_stale_held_count_is_409`, `api_delete_needs_cookie_header_and_origin`, `api_delete_logs_ids_and_discard_count`; extend `unknown_api_route_is_404_after_auth` so `DELETE /api/pages` (no id) is still 404 `not_found`. Run `cargo test -p agent-office --test browser_api` and expect FAIL
- [x] 3.2 Add `DELETE /api/pages/{id}` and its success log line to `crates/agent-office/src/service/browser_api.rs` per `design.md` D4 and Global Constraints; verify `cargo test -p agent-office --test browser_api` passes
- [x] 3.3 Run clippy and fmt as in 1.3; expect PASS
- [x] 3.4 Commit "Add the browser delete route"

## 4. Delete in the Browser

Review tier: T2 (UI that removes data; staged-work restore rule).

- [x] 4.1 Write the failing unit tests. In `web/src/answer/staged.test.ts`: `staged_record_from_other_creation_is_not_restored` (also replaced on the next save) and `staged_record_without_created_restores`. In `web/src/answer/carry.test.ts`: `carry_over_keeps_created`. In `web/src/live.test.ts`: `page_deleted_rereads_open_page` (on 404 no page value is left) and `page_deleted_for_other_page_is_ignored`. Run `pnpm --dir web test` and expect FAIL
- [x] 4.2 Write the failing end-to-end tests in `web/e2e/delete.spec.ts`: `delete_page_from_header_with_confirm`, `delete_confirm_refreshes_when_new_answer_arrives`, `delete_work_page_confirm_names_shared_rows`, `delete_disabled_while_answer_claimed`, `open_tab_shows_deleted_notice`, `open_tab_does_not_carry_staged_work_onto_recreated_page`, `unsent_submit_for_deleted_page_is_dropped`, `staged_work_from_deleted_page_is_dropped_on_recreated_page` (add `holdStore(svc, ms)` to `web/e2e/harness.ts` first; the stale-count and unsent-submit mechanisms are in `design.md` D5); run the e2e steps and expect FAIL in `delete.spec.ts` only
- [x] 4.3 Implement per `design.md` D5: `web/src/types.ts`, `web/src/api.ts`, `web/src/live.ts`, `web/src/answer/types.ts`, `web/src/answer/staged.ts`, `web/src/answer/carry.ts`, `web/src/pages/PageHeader.vue`, new `web/src/pages/DeleteConfirm.vue`, `web/src/views/PageView.vue`; verify the e2e steps pass, including every M2 spec in `web/e2e/` and `web_src_has_no_html_sinks`
- [x] 4.4 Commit "Delete pages from the browser"

## 5. Skill and Docs

Review tier: T1 (text and a text test).

- [x] 5.1 Write the failing test `skill_covers_removing_pages` in `crates/agent-office/tests/plugin_files.rs`; run `cargo test -p agent-office --test plugin_files` and expect FAIL
- [x] 5.2 Add the "Remove Pages When Done" section to `plugin/skills/agent-office/SKILL.md` per `design.md` D6, and the `delete` command to the command list in `README.md`; verify `cargo test -p agent-office --test plugin_files` passes and `claude plugin validate plugin` reports no errors
- [x] 5.3 Commit "Teach the skill to delete pages"

## 6. Acceptance, Docs and Archive

Review tier: T1 (a hands-on check; machine changes ask the owner first).

- [ ] 6.1 With the owner's yes for the machine changes: stop the service (`agent-office service uninstall` keeps the data), back up the database through SQLite (in the service's home: `sqlite3 agent-office.sqlite ".backup agent-office.sqlite.m3-backup"`), build a release binary, and reinstall the service from this branch (`agent-office service install`); verify `agent-office service status` reports it running and the existing pages are listed in the browser
- [ ] 6.2 In the browser, delete the two leftover test pages `m2-manual-check` and `manual-check-options` with the Delete control, noting the counts each confirm step showed; verify both are gone from the list in every open tab. Then, from a plain terminal in a test folder outside the repo, with `--session ao-delete-check` on every command (no plugin hooks run there), publish an obviously-test options page ("Test: Delete Check"), answer it in the browser, run `agent-office delete` (expect exit 3 `answers_pending`), `agent-office take`, and `agent-office delete` again (expect the last version); verify the page is gone from the list with its tab still open showing the deleted notice. Record the results in `design.md` under an "Acceptance" heading. No test page may be left behind
- [ ] 6.3 Update `docs/roadmap.md` (Page deletion row: done) and the `README.md` status; verify both name page deletion as done
- [ ] 6.4 Archive: `openspec archive add-page-delete --yes`; verify `openspec validate --all --strict` passes and `openspec/specs/page-store/spec.md` has "Page Deletion"
- [ ] 6.5 Commit "Archive add-page-delete"

## Acceptance Commands

- `cargo test --workspace`
- `cargo test --release -p agent-office --test service`
- `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`
- `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web e2e`
- `openspec validate --all --strict`
- `claude plugin validate plugin`
