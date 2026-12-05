# Tasks: Add UX Polish

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Rust tests use a temporary home and port 0. Playwright tests start their own service through `web/e2e/harness.ts`. See `design.md` for interfaces, constants, copy and decisions. Groups run in order; each ends with its own tests passing.

"The e2e steps" means, from the repo root: `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test` and `pnpm --dir web e2e`.

## 0. Start After M4

Review tier: T1 (merge and spec re-sync, no new behaviour).

- [x] 0.1 Confirm `add-unattended-reopen` is merged and archived on `origin/main` (`openspec list --all --json` shows it archived; `crates/ao-core/src/migrations/0004_unattended.sql` exists); if not, stop: this change waits for it. Merge `origin/main` into `feat/add-ux-polish` with one merge commit, keeping both rows in `docs/roadmap.md`. If M4 landed with another migration number or schema version, renumber `0005` and every "version 5" in this change to follow it and say so in `design.md`
- [x] 0.2 Compare `openspec/changes/add-ux-polish/specs/service-lifecycle/spec.md` "Single Writer Store" word for word with the merged `openspec/specs/service-lifecycle/spec.md`: it must equal the merged text plus only version 5 and the `migration_0005_adds_list_fields` scenario. Check that the MODIFIED `browser-api` "Page List With Waiting on You" and `page-store` "Page Listing" still equal the merged text plus only this change's additions. Check M4's page read field name (`unattended.run`) against `design.md` D7. Fix any drift; run `openspec validate add-ux-polish --strict` and expect PASS
- [x] 0.3 Baseline: run the Acceptance Commands below; record any failure that also fails on `origin/main` as pre-existing in `design.md`
- [x] 0.4 Commit "Bring in M4 and re-sync the UX polish deltas"

## 1. Store: Pins, Change Time, Labels and Events

Review tier: T3 (schema migration; events every browser and `wait` reads).

- [x] 1.1 Write the failing tests. In `crates/ao-core/tests/pages.rs`: `page_summary_has_change_time_pin_and_counts`, `publish_and_patch_set_updated_ms`, `answers_and_pins_leave_updated_ms`, `pin_sets_and_clears_pinned_ms`, `pin_survives_republish_and_takeover`, `recreated_page_starts_unpinned`, `pin_unknown_page_is_not_found`; keep `pages_lists_every_page` passing. In `crates/ao-core/tests/sessions.rs`: `session_label_from_folder`, `session_label_falls_back_and_is_cut`, `owner_status_applies_stale_rule_and_reports_open_run` (open runs with M4's doc-hidden `open_bare_run`), `owner_statuses_refuses_bad_session_id`. In `crates/ao-core/tests/events.rs`: `turn_change_emits_session_changed_once`, `busy_hook_refreshes_after_five_minutes`, `busy_hooks_seconds_apart_refresh_each_window`, `busy_hook_after_stale_turn_emits_session_changed`, `idle_hook_after_stale_turn_sends_nothing`, `pin_change_emits_page_pinned`. In `crates/ao-core/tests/db.rs`: `migration_0005_adds_list_fields` (builds a version-4 database by hand with a page at version 2 whose version 2 has `created_ms` 7000), and update `open_creates_schema_v1`, `open_is_idempotent`, `migration_0002_adds_turn_columns`, `migration_0003_adds_deleted_pages` and `migration_0004_adds_unattended_setting` to expect version 5 and the two columns. Run `cargo test -p ao-core` and expect FAIL
- [x] 1.2 Add `crates/ao-core/src/migrations/0005_list_fields.sql` (Global Constraints) and register it in `crates/ao-core/src/db.rs`; add `SessionChanged` and `PagePinned` to `crates/ao-core/src/events.rs`; add the summary and page-view fields and `OwnerStatus` to `crates/ao-core/src/model.rs`; set `updated_ms` in `publish` and `patch_state`, add `set_pinned` and the summary columns in `crates/ao-core/src/pages.rs`; add `session_label`, `owner_statuses` and the turn-change event in `record_hook` in `crates/ao-core/src/sessions.rs`; add the two events to `names_session` in `crates/agent-office/src/service/runner.rs`; all per `design.md` D2. Verify `cargo test -p ao-core` passes (every earlier test included) and `cargo build --workspace` passes
- [x] 1.3 Run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [x] 1.4 Commit "Store pins, change times and session labels, with their events"

## 2. Browser API: Owners and the Pin Route

Review tier: T2 (a new authenticated write route; wider reads that must not leak folders).

- [x] 2.1 Write the failing tests in `crates/agent-office/tests/browser_api.rs`: `api_pages_includes_owner_sessions`, `api_page_includes_owner`, `api_pin_and_unpin_page`, `api_pin_refuses_bad_body_and_unknown_page`, `api_pin_needs_cookie_header_and_origin`, `api_pin_logs_route_and_page_only`; keep `api_pages_lists_summaries_and_waiting_in_one_read`, `api_page_includes_answers_without_tokens` and `unknown_api_route_is_404_after_auth` passing. Run `cargo test -p agent-office --test browser_api` and expect FAIL
- [x] 2.2 Add `sessions` to `list_pages`, `owner` to `get_page`, and `PUT /api/pages/{id}/pin` with its log line in `crates/agent-office/src/service/browser_api.rs` per `design.md` D3; verify `cargo test -p agent-office` passes
- [x] 2.3 Write `wait_ignores_session_and_pin_events` in `crates/agent-office/tests/cli.rs`: while `agent-office wait` runs for a session, post a `user_prompt_submit` hook for it over the socket and pin one of its pages with a paired client's `PUT /api/pages/{id}/pin`; assert `wait` is still running, then submit an answer and assert it returns. Expect PASS without code changes (`wait` matches only `answer_changed` and `resync`); if it fails, fix `crates/agent-office/src/cli/wait.rs` to ignore unknown types
- [x] 2.4 Run clippy and fmt as in 1.3; expect PASS
- [x] 2.5 Commit "Expose page owners and pins to the browser"

## 3. Web Data Layer

Review tier: T1 (pure modules and types, unit-tested).

- [x] 3.1 Write the failing unit tests. New `web/src/find/match.test.ts`: `match_needs_every_word_ignoring_case_and_accents`, `empty_query_matches_all`. New `web/src/list/model.test.ts`: `filters_waiting_open_closed`, `sorts_changed_newest_oldest_title_with_pinned_first`, `query_round_trips_and_drops_defaults`, `held_view_keeps_order_and_marks_gone`, `held_view_counts_pending_changes`. New `web/src/text/age.test.ts`: `age_text_steps_from_just_now_to_date`. New `web/src/agent/indicator.test.ts`: `indicator_prefers_run_then_turn`, `busy_turn_reads_idle_after_30_minutes_without_event`, `early_wake_still_reads_the_stale_moment`, `use_now_needs_a_scope`, `next_change_at_is_earliest_stale_moment`. New `web/src/toast/toasts.test.ts`: `first_listing_sets_baseline_without_toasts`, `page_entering_waiting_toasts_once`, `open_page_never_toasts`, `toast_leaves_when_page_stops_waiting`, `toast_timer_hides_after_ten_seconds_and_pauses_on_hover`, `at_most_three_toasts` (fake timers). In `web/src/live.test.ts`: `session_changed_for_page_session_rereads_page`, `page_pinned_does_not_reread_open_page`, `listing_rereads_on_owner_and_pin_events`. Run `pnpm --dir web test` and expect FAIL
- [x] 3.2 Implement `web/src/types.ts`, `web/src/api.ts` (`PUT`), `web/src/live.ts`, `web/src/find/match.ts`, `web/src/list/model.ts`, `web/src/text/age.ts`, `web/src/agent/indicator.ts` and `web/src/toast/toasts.ts` per `design.md` D4; update fixtures in `web/src/live.test.ts` and `web/src/answer/staged.test.ts` for the new fields; verify `pnpm --dir web typecheck` and `pnpm --dir web test` pass
- [x] 3.3 Commit "Add the list, matcher, age, indicator and toast models"

## 4. Page List: Rows, Search, Sort, Filter, Pins, Row Delete, Clear Closed, Held Order

Review tier: T2 (UI that deletes pages in bulk; the held list guards against misclicks).

- [x] 4.1 Add harness helpers to `web/e2e/harness.ts`: `hook(svc, session, event, folder = '/u/repos/alpha', configDir = '/u/.claude')` (posts `POST /sessions/hook` over the socket with `session`, `folder`, `config_dir` and `event`) and `pin(page, id, pinned)` (a `PUT` from the paired page, for setup only). Tests that show ages use Playwright's `page.clock` (`install`, then `fastForward`) rather than waiting. Write the failing end-to-end tests in new `web/e2e/list.spec.ts`: `list_row_shows_state_owner_and_age`, `list_filter_sort_and_search_follow_url`, `pinned_pages_sort_first`, `search_with_no_match_offers_clear`, `pin_from_row_moves_page_first_in_every_tab`, `delete_from_row_uses_confirm_step_and_stays_on_list`, `clear_closed_removes_only_closed_unpinned_delivered_pages`, `clear_closed_reports_page_refused_after_new_answer` (submits the message over the socket after the confirm step shows), `list_holds_order_while_pointer_inside`, `own_pin_and_search_apply_while_held`, `deleted_row_greys_in_place_while_held`. Run the e2e steps and expect FAIL in `list.spec.ts` only
- [x] 4.2 Implement per `design.md` D5: move the delete request out of `web/src/views/PageView.vue` into new `web/src/pages/deletePage.ts` unchanged; new `web/src/list/PageRow.vue`, `web/src/list/ListToolbar.vue`, `web/src/list/HeldList.vue`, `web/src/list/RowDelete.vue`, `web/src/list/ClearClosed.vue`; rewire `web/src/views/PageList.vue` and `web/src/views/Waiting.vue`; styles in `web/src/app.css`. Verify the e2e steps pass, including every earlier spec in `web/e2e/` and `web_src_has_no_html_sinks`
- [x] 4.3 Commit "Search, sort, filter, pin and tidy the page list"
- [x] 4.4 After the branch review: write the failing tests `deleted_row_keeps_keyboard_focus_while_held`, `clear_closed_list_holds_and_keeps_changed_pages` and `listing_ignores_sessions_that_own_no_listed_page` in `web/e2e/list.spec.ts`; then a gone row in `web/src/list/PageRow.vue` turns inert only once focus has left it, `web/src/list/ClearClosed.vue` keeps its lists from when it opened and skips pages changed since, and the listing in `web/src/live.ts` ignores turn and run events of sessions that own no listed page; the rollback test in `crates/ao-core/tests/db.rs` checks the README only, so archiving can't break it. Verify the e2e steps pass

## 5. Command-K Finder

Review tier: T2 (modal dialog, focus capture and restore over the group 3 matcher).

- [x] 5.1 Write the failing end-to-end tests in new `web/e2e/finder.spec.ts`: `finder_opens_page_from_keyboard`, `finder_escape_returns_focus`, `finder_keeps_highlight_when_list_changes` (also rests the pointer over the results and asserts their order doesn't change while a new page arrives). Run the e2e steps and expect FAIL in `finder.spec.ts` only
- [x] 5.2 Implement `web/src/find/Finder.vue` and its key listener in `web/src/App.vue` per `design.md` D6; verify the e2e steps pass
- [x] 5.3 Commit "Add the Command-K finder"

## 6. Toasts, Agent Indicator, Made-By Line, Message Button, Try Again

Review tier: T2 (holds the test of the owner's hard rule that nothing moves the screen).

- [x] 6.1 Write the failing end-to-end tests (ages through `page.clock`, as in 4.1). New `web/e2e/toast.spec.ts`: `toast_appears_when_page_starts_waiting_without_moving_focus`, `no_toast_for_open_page_or_pages_waiting_at_load`. New `web/e2e/agent.spec.ts`: `agent_indicator_follows_turn_live`, `page_header_shows_made_by_line`, `message_button_focuses_message_box`, `read_error_shows_try_again_that_reads_again` (`page.clock.install()` before `goto`, then `page.clock.pauseAt` once loading starts, so the tracker's retry timer can't fire; `page.route` answers `GET /api/pages/<id>` with 500 until the error and Try Again show, then is removed; the test presses Try Again and asserts a GET followed the press and the page shows), `live_changes_never_move_focus_or_route` (records `document.activeElement`, the caret, `scrollY` and the URL before and after the changes in the scenario). Run the e2e steps and expect FAIL in those two files only
- [x] 6.2 Implement per `design.md` D7: new `web/src/toast/Toasts.vue` and `web/src/agent/AgentDot.vue`; mount the toasts in `web/src/App.vue`; `AgentDot` in `web/src/list/PageRow.vue`; made-by line and Message button in `web/src/pages/PageHeader.vue`; `focus()` in `web/src/answer/MessageBox.vue`; Message handling and Try Again in `web/src/views/PageView.vue`; styles in `web/src/app.css`. Verify the e2e steps pass
- [x] 6.3 Commit "Show agent status, made-by lines and toasts for waiting pages"

## 7. Accessibility Pass

Review tier: T1 (fixes found by the check; one dev dependency).

- [x] 7.1 Add `@axe-core/playwright` to `web/package.json` devDependencies with `pnpm --dir web add -D @axe-core/playwright` (pinned exact, like the others) and commit the lockfile. Write the failing end-to-end tests in new `web/e2e/a11y.spec.ts`: `a11y_no_serious_violations_light_and_dark` (list with rows, an options page, the finder open, the delete confirm step, the Clear Closed confirm step and a toast, each in light and dark, in a context with `bypassCSP: true`), `row_actions_and_finder_work_from_keyboard`. Run the e2e steps; record what fails
- [x] 7.2 Fix every serious or critical finding and the keyboard gaps in the files they name (expected: `web/src/app.css` focus marks and contrast, button names, `aria-current` in `web/src/App.vue`); list each fix in the commit body. Verify the e2e steps pass
- [x] 7.3 Commit "Pass the accessibility check in light and dark"

## 8. Docs, Acceptance and Archive

Review tier: T1 (a hands-on check; machine changes ask the owner first).

- [x] 8.1 Update `README.md` (the list, finder, pins, Clear Closed, toasts, indicator) and the roadmap row in `docs/roadmap.md`; verify both name the UX milestone's state; and add a test beside `readme_rollback_restores_v3_schema` that applies the Migration Plan's v5→v4 rollback SQL and checks version 4 and the dropped columns
- [x] 8.2 With the owner's yes for the machine changes: stop the service (`agent-office service uninstall` keeps the data), back up the database through SQLite (`sqlite3 agent-office.sqlite ".backup agent-office.sqlite.pre-ux-backup"` in the service's home), build a release binary and reinstall from this branch (`agent-office service install`); verify `agent-office service status` reports it running, `sqlite3 agent-office.sqlite "PRAGMA user_version"` prints 5, and the existing pages are listed
- [x] 8.3 Hands-on, on real pages in the owner's browser: search, filter and sort; the finder from another page; pin and unpin; delete a test page from its row; Clear Closed Pages on test pages only; a toast while typing on another page; the indicator while a session works; and a keyboard-only walk of the list, a page and the finder. Publish only obviously-test pages from a plain terminal with `--session ao-ux-check`, and delete them all afterwards. Record the results in `design.md` under an "Acceptance" heading
- [x] 8.4 Archive: `openspec archive add-ux-polish --yes`; point the links in `README.md` and `docs/roadmap.md` at the archived folder and mark the milestone done there; verify `openspec validate --all --strict` passes, `openspec/specs/browser-ui/spec.md` has "Command-K Finder", and `cargo test --workspace` still passes
- [x] 8.5 Commit "Archive add-ux-polish"

## Acceptance Commands

- `cargo test --workspace`
- `cargo test --release -p agent-office --test service`
- `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`
- `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web e2e`
- `openspec validate --all --strict`
- `claude plugin validate plugin`
