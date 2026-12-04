# Tasks: Add Unattended Reopen, Stop and Notifications (M4)

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Every Rust test uses a temporary home and port 0; runner tests use a temporary project folder and config dir and the fake `claude` from 5.1, never the real one. See `design.md` for interfaces, constants and decisions. Groups run in order; groups 7 and 8 have disjoint write sets and may run in parallel after group 6.

## 0. Start After Page Delete

Review tier: T1 (merge and spec re-sync, no new behaviour).

- [x] 0.1 Confirm `add-page-delete` is merged and archived on `origin/main` (`openspec list --all --json` shows it archived; `crates/ao-core/src/migrations/0003_deleted_pages.sql` exists); merge `origin/main` into this branch with one merge commit. If page delete landed with another migration number or schema version, renumber `0004` and every "version 4" in this change to follow it
- [x] 0.2 Compare each MODIFIED requirement in `openspec/changes/add-unattended-reopen/specs/` word for word with the merged `openspec/specs/`: each must equal the merged text plus only this change's additions (in particular `service-lifecycle` "Single Writer Store", which page delete also modified); check that `live-updates` "Change Events After Commit" is untouched by this change; fix any drift; run `openspec validate add-unattended-reopen --strict` and expect PASS
- [x] 0.3 Baseline: run the Acceptance Commands below; record any failure that also fails on `origin/main` as pre-existing in `design.md`
- [x] 0.4 Commit "Bring in page delete and re-sync the M4 deltas"

## 1. Notification Spike (One Hour)

Review tier: T0 (throwaway check; the helper's code is reviewed in group 7).

- [x] 1.1 Write `macos/notifier/main.swift`, `macos/notifier/Info.plist` and `macos/notifier/build.sh` as in `design.md` D6; run `macos/notifier/build.sh` and expect `target/notifier/AgentOfficeNotifier.app` with an ad-hoc signature (`codesign -dv` shows `Signature=adhoc`)
- [x] 1.2 With the owner present: run `target/notifier/AgentOfficeNotifier.app/Contents/MacOS/agent-office-notifier post <an existing page id> "Spike"` from a terminal, accept the permission prompt, quit the helper, click the notification; expect the browser to open that page through `agent-office open`
- [x] 1.3 Record what happened (prompt, post, click with the helper not running, time spent) under "Notification Spike" in `design.md`. If it failed or ran past an hour: stop, draft group 7 for browser notifications, and bring that revision to the owner before going on
- [x] 1.4 Commit "Add the notifier helper and record the spike"

## 2. Store: Setting, Eligibility, Filter and Runs

Review tier: T3 (schema migration and the claim filter that guards every unattended delivery).

- [x] 2.1 Write the failing tests. New `crates/ao-core/tests/runs.rs`: `unattended_setting_is_off_by_default`, `set_unattended_records_on_time_once`, `page_is_eligible_while_requested_version_is_current`, `republish_without_request_makes_page_ineligible`, `agent_made_answer_never_starts_a_run`, `answer_made_before_turn_on_never_starts_a_run`, `answer_made_before_stop_never_starts_a_run`, `setting_off_never_starts_a_run`, `unrequested_page_never_starts_a_run`, `session_without_hooks_is_never_reopened` (each asserts `run_candidates` leaves the session out and `open_run` returns `None`), `third_run_waits_for_a_free_slot`, `second_run_waits_for_the_gap`, `open_run_claims_at_most_eight`, `stop_sets_aside_held_answers_made_before`, `prune_removes_old_closed_runs_only`; added after branch review: `lease_sweep_skips_answers_of_open_runs`, `stop_sets_aside_answers_claimed_by_the_runs_hooks`, `stop_sets_aside_answers_left_out_before_release`, `stopped_run_claims_nothing_more`, `answer_on_unrequested_version_stays_out_after_republish`, and in cycle 2 `answers_made_on_a_requested_version_stay_eligible_after_republish` and `republish_without_request_withdraws_answers_made_on_a_requested_version`, `takeover_does_not_mark_another_sessions_run_stopped`, `stop_leaves_a_claim_made_before_the_run_alone`. In `crates/ao-core/tests/answers.rs`: rewrite `open_run_filters_claim_to_confirmed_person_made_answers` to the new scenario (name kept; after branch review it also expects a message made on version 1 after version 2 was published to stay blocked), add `filter_ignores_setting_turned_off_mid_run`. In `crates/ao-core/tests/pages.rs`: `unattended_request_is_cleared_by_plain_republish`, `takeover_without_request_clears_it`, `publish_does_not_move_hook_recorded_folder`, `publish_sets_folder_before_any_hook`. In `crates/ao-core/tests/pages.rs` also update `publish_new_page_is_version_1_with_seeded_state`, which reads `confirmed_version`. In `crates/ao-core/tests/sessions.rs`: `hook_records_path_up_to_16_kib`, `session_status_reports_open_run`, and update `session_status_reports_pages_and_held` to expect `run_open: false`. In `crates/ao-core/tests/events.rs`: `run_and_setting_changes_emit_events`. In `crates/ao-core/tests/db.rs`: `migration_0004_adds_unattended_setting` (after branch review it also expects old requests cleared; and after branch review `readme_rollback_restores_v3_schema`, against `tests/fixtures/rollback_v4.sql`, which the README must hold word for word), and update `open_creates_schema_v1`, `open_is_idempotent`, `migration_0002_adds_turn_columns` and `migration_0003_adds_deleted_pages` to expect version 4. Run `cargo test -p ao-core` and expect FAIL
- [x] 2.2 Add `crates/ao-core/src/migrations/0004_unattended.sql` and register it; add `crates/ao-core/src/settings.rs` and `crates/ao-core/src/runs.rs` (including `finish_failed_run` and the doc-hidden `open_bare_run`); change `CLAIM_SQL` in `crates/ao-core/src/answers.rs` to use `ELIGIBLE_SQL`; change the publish upsert and request rule in `crates/ao-core/src/pages.rs`; add `path` to `record_hook` and `run_open` to `SessionStatus` in `crates/ao-core/src/sessions.rs`; add the two events in `crates/ao-core/src/events.rs`; replace `confirmed_version` with `unattended_requested` in `PageView` in `crates/ao-core/src/model.rs`; all as in `design.md` D1 and D2. Verify `cargo test -p ao-core` passes (every earlier test included)
- [x] 2.3 Update `web/src/types.ts` (`confirmed_version` becomes `unattended_requested: boolean`) and the fixtures in `web/src/answer/staged.test.ts` and `web/src/live.test.ts`; verify `pnpm --dir web test` passes
- [x] 2.4 Run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [x] 2.5 Commit "Store the unattended setting, per-version requests and runs"

## 3. Sessions, Socket and Hooks

Review tier: T2 (changes hooks that run in every plugin session).

- [x] 3.1 Write the failing tests. In `crates/agent-office/tests/service.rs`: update `session_routes_over_socket` (posts a `path`, reads `run_open: false`). In `crates/agent-office/tests/cli.rs`: `publish_without_flag_clears_unattended_request`, after branch review `publish_help_says_a_plain_publish_withdraws_the_request`, and update `publish_request_unattended_records_requested_version` to also read `unattended_requested: true`. In `crates/agent-office/tests/hooks.rs`: `hook_sends_its_path`, `session_start_is_quiet_during_run`, `stop_during_run_delivers_without_wait_line`, `stop_never_nudges_during_run`, `stop_delivers_without_wait_line_when_status_fails`; in `crates/agent-office/tests/service.rs` also `test_hooks_need_the_variable`; the existing `stop_*` and `session_start_*` tests must still pass. Runs are opened and closed with the debug test-hook routes `POST /test-hooks/open-run {session}` → `{run}` and `POST /test-hooks/close-run {run}`, and the setting is turned on with `POST /test-hooks/set-unattended {on}` (eligible answers need it). Run `cargo test -p agent-office --test service --test hooks` and expect FAIL
- [x] 3.2 In `crates/agent-office/src/service/agent_api.rs`: accept `path` on `POST /sessions/hook`, add `run_open` to `GET /sessions/{id}`, add the three test-hook routes (`open-run` calls `Store::open_bare_run`, `close-run` calls `close_run` with outcome `done`, `set-unattended` calls `set_unattended`). In `crates/agent-office/src/cli/hook.rs`: send `PATH`; SessionStart prints nothing while `run_open`; Stop reads the status first, leaves out the wait line and never nudges while `run_open`. Verify `cargo test -p agent-office` passes
- [x] 3.3 Run clippy and fmt as in 2.4; expect PASS
- [x] 3.4 Commit "Report open runs to hooks and record the session PATH"

## 4. Liveness and Dialog Helpers

Review tier: T3 (false "not live" forks a transcript; the dialog guards the setting).

- [x] 4.1 Write the failing tests in new `crates/agent-office/tests/liveness.rs`: `missing_sessions_folder_is_not_live`, `reused_pid_with_other_start_time_is_not_live`, `start_time_off_by_whole_hours_counts_as_live`, `start_time_a_week_off_is_not_live`, `unreadable_sessions_folder_counts_as_live` (folder mode 000), `unparseable_proc_start_counts_as_live`, `session_file_with_own_pid_is_live` (this test's pid and its `ps -o lstart=`; the unit check behind `live_session_is_not_reopened`), `transcript_age_reads_newest_match`, `missing_proc_start_counts_as_live`, `pid_this_user_cannot_signal_counts_as_live`, `dead_pid_is_not_live`, `half_written_file_named_by_live_pid_counts_as_live`, `oversized_session_file_counts_as_live`, `unreadable_project_folder_gives_no_transcript_age`, `future_transcript_mtime_gives_negative_age`; added after branch review: `start_time_a_second_off_counts_as_live`, `session_file_without_session_id_named_by_live_pid_counts_as_live`, `session_file_without_session_id_named_by_the_session_counts_as_live`; cycle 2 adds `liveness_says_when_an_unknown_file_holds_the_session`; in new `crates/agent-office/tests/dialog.rs`: `dialog_script_is_constant_and_text_is_argv`, `only_exact_turn_on_result_confirms`, `confirm_unattended_reads_the_dialog_result`, `dropped_dialog_request_keeps_the_lock`. Run `cargo test -p agent-office --test liveness --test dialog` and expect FAIL
- [x] 4.2 Add `crates/agent-office/src/service/liveness.rs` and `crates/agent-office/src/service/dialog.rs` as in `design.md` D3 and register them in `crates/agent-office/src/service/mod.rs`; verify the tests pass
- [x] 4.3 Run clippy and fmt as in 2.4; expect PASS
- [x] 4.4 Commit "Add the liveness check and the confirmation dialog"

## 5. Reopen Runner

Review tier: T3 (spawns unattended agent runs; exactly-once delivery; process lifetime).

- [x] 5.1 Add `crates/agent-office/tests/fixtures/fake-claude.sh`: records argv, working folder, `PATH`, `CLAUDE_CONFIG_DIR` and stdin into files named by its session id, then acts on a mode file in that folder (`exit0`, `exit1`, `sleep <s>`, `hooks <s>`: calls `agent-office hook user-prompt-submit` and `agent-office hook stop` with the session's stdin JSON every 10 s for `<s>` seconds, saving their stdout, then exits 0)
- [x] 5.2 Write the failing tests in new `crates/agent-office/tests/runner.rs`. Each starts the service with `AGENT_OFFICE_TEST_HOOKS=1`, `AGENT_OFFICE_CLAUDE=<fake>` and short timings (`QUIET` 300 ms, `SETTLE` 100 ms, `GAP` 2,000 ms, `CAP` 3,000 ms, `GRACE` 500 ms, `RENEW` 1,000 ms; `reopen_run_does_not_redeliver_its_own_answers` keeps `RENEW` at 10,000 ms, and it and `startup_ends_orphan_run_process` set `CAP` to 60,000 ms), registers the session with a hook event, gives it a transcript older than `QUIET`, turns the setting on with `POST /test-hooks/set-unattended {on}` (from group 3), and publishes a requested page: `run_uses_exact_argv_folder_and_env`, `run_input_has_note_then_answers`, `run_takes_eight_and_leaves_the_rest_held`, `run_after_failure_carries_cut_off_note`, `reopen_run_does_not_redeliver_its_own_answers` (45 s run), `unattended_run_hooks_cannot_take_unrequested_page_answers`, `run_exit_0_acks_answers`, `run_failure_releases_answers`, `three_failed_runs_set_answers_aside`, `run_over_cap_is_killed_and_timed_out`, `delete_during_run_is_refused_and_run_unaffected`, `live_session_is_not_reopened`, `recent_transcript_change_defers_the_run`, `missing_transcript_means_no_run`, `startup_ends_orphan_run_process` (SIGKILL the service during a `sleep 60` run, restart, check the fake's pid is gone and the run reads `service-restarted`), `run_logs_hold_no_content`; added after the group 5 review: `default_config_dir_run_gets_no_config_var_and_fallback_path`, `republish_with_request_starts_a_run` (renamed `republish_with_request_counts_only_answers_on_it` in branch review, when answers on an unrequested version stopped counting; cycle 2 adds `run_republish_keeps_the_rest_eligible`), `answer_too_long_to_show_never_spawns` (its next run has no cut-off note), `oversized_batch_narrows_to_an_answer_that_fits_alone`, and a positive control in `unattended_run_hooks_cannot_take_unrequested_page_answers`. Add unit tests in `crates/agent-office/src/service/runner.rs`: `run_ack_lost_is_recorded_not_retried` and `finish_treats_not_found_as_done` against the pure finish step, `run_overrides_need_test_hooks` against `RunnerConfig::from_vars`, and `runner_sets_no_timer_without_candidates` against the pure recheck scheduler; added after the review: `finish_step_follows_stop_then_cap_then_exit` (a capped exit 0 is `timed-out`), `renewal_lost_lease_makes_exit_0_ack_lost` and `orphan_start_time_must_fall_near_the_run_start`; added after branch review: `drop_guard_retries_the_decided_finish` and `blocked_session_skips_outside_guards_until_recheck` (unit), `service_sigterm_ends_run_processes` (in `crates/agent-office/tests/runner.rs`); cycle 2 adds `try_start_holds_back_while_shutting_down` (unit); in `crates/ao-core/tests/runs.rs`, `run_that_never_spawned_is_not_a_cut_off`; cycle 3 adds `run_closed_by_a_restart_before_it_spawned_is_not_a_cut_off` there. Run `cargo test -p agent-office --test runner` and expect FAIL
- [x] 5.3 Implement `crates/agent-office/src/service/runner.rs` as in `design.md` D4 (`RunnerConfig::from_vars`, reading every runner override in Global Constraints and the test-hook list including `AGENT_OFFICE_RUN_SPAWN_DELAY_MS`; the candidate loop and recheck scheduler, input, run state and Stop ordering, spawn, renewal, cap, finish step, drop guard, shutdown signal handling); end orphaned run processes before `close_open_runs` in `crates/agent-office/src/service/store_thread.rs`; start the runner after that in `crates/agent-office/src/service/mod.rs`. Verify `cargo test -p agent-office` passes
- [x] 5.4 Call `prune_runs` from the service's hourly prune in `crates/agent-office/src/service/mod.rs` (it also runs at start), and give the fixture run in `startup_closes_open_runs` a recent end time so the startup prune keeps it; verify `cargo test -p agent-office` passes (added after group 2: the spec's `prune_removes_old_closed_runs_only` needs the hourly prune to call it)
- [x] 5.5 Run clippy and fmt as in 2.4; expect PASS
- [x] 5.6 Commit "Add the unattended reopen runner"

## 6. Browser Routes

Review tier: T3 (the browser route is the only way to turn the setting on).

- [x] 6.1 Add `crates/agent-office/tests/fixtures/fake-osascript.sh` (records its argv; prints or exits per a mode file). Write the failing tests in `crates/agent-office/tests/browser_api.rs`: `settings_turn_on_after_dialog_confirms`, `settings_stay_off_when_dialog_cancelled`, `settings_turn_off_without_dialog`, `settings_routes_need_cookie_and_header`, `api_stop_ends_run_and_reports_set_aside`, `api_stop_without_run_changes_nothing`, `api_page_reports_unattended_status`, `stop_ends_the_run` (fake `claude` in `sleep 60`; its process group is gone within 6 s), `stop_before_spawn_never_starts_the_process` (`AGENT_OFFICE_RUN_SPAWN_DELAY_MS=3000`; Stop pressed during the delay), `stop_finishes_when_the_browser_goes_away` (Stop waits on a held store while the client closes; the run still ends `stopped`), `dropped_dialog_request_leaves_setting_off`; after branch review, `api_page_reports_unattended_status` also checks `stopped` after a Stop, and both Stop route tests the reply's `run`; run `cargo test -p agent-office --test browser_api` and expect FAIL
- [x] 6.2 Add `GET /api/settings`, `POST /api/settings/unattended` and `POST /api/pages/{id}/stop`, and the `unattended` field on `GET /api/pages/{id}`, in `crates/agent-office/src/service/browser_api.rs` as in `design.md` D5, with `AGENT_OFFICE_OSASCRIPT` read as a test hook; verify `cargo test -p agent-office` passes
- [x] 6.3 Run clippy and fmt as in 2.4; expect PASS
- [x] 6.4 Commit "Add the settings and Stop routes"

## 7. Notifications

Review tier: T2 (runs a helper per page title; install writes into the home).

- [x] 7.1 Add `crates/agent-office/tests/fixtures/fake-notifier.sh` (appends its argv, one JSON array per line, to a file). Write the failing tests in new `crates/agent-office/tests/notify.rs`: `notifies_once_when_page_enters_waiting`, `no_notification_for_pages_waiting_at_start`, `notifies_again_after_page_leaves_and_reenters`, `notification_title_is_cut_to_120_chars`, `notification_title_passed_as_one_argument`, `missing_notifier_posts_nothing_and_warns_once`; in `crates/agent-office/tests/launchd.rs`: `install_places_notifier_bundle_by_rename`, `uninstall_removes_notifier_bundle_only`, `uninstall_removes_leftover_notifier_temp_copies`, and after branch review `install_goes_on_when_notifier_copy_fails` (cycle 2 extends it to an install with no earlier helper) and `install_removes_its_copy_when_the_earlier_helper_cannot_move`; unit tests in `crates/agent-office/src/service/notify.rs`: `hung_helper_is_killed_after_limit` (against `AppNotifier::with_limit`) and `notifier_override_needs_test_hooks` (against `notifier_program`). Run `cargo test -p agent-office --test notify --test launchd` and expect FAIL
- [x] 7.2 Finish `macos/notifier/main.swift` as in `design.md` D6 (click handling and the 10 s exit); add `crates/agent-office/src/service/notify.rs` and start it in `crates/agent-office/src/service/mod.rs`; add the bundle copy and removal to `crates/agent-office/src/launchd.rs`. Verify `cargo test -p agent-office` passes and `macos/notifier/build.sh` succeeds
- [x] 7.3 Run clippy and fmt as in 2.4; expect PASS
- [x] 7.4 Commit "Post a notification when a page starts waiting"

## 8. Browser UI

Review tier: T2 (security-relevant controls in the UI; text still never markup).

- [x] 8.1 Write the failing Playwright tests in new `web/e2e/unattended.spec.ts`, starting the service through `web/e2e/harness.ts` with the test hooks and the fake `claude` and `osascript` from groups 5 and 6: `settings_view_turns_unattended_on_and_off`, `settings_view_shows_not_turned_on`, `page_shows_unattended_mark_and_off_hint`, `run_banner_stop_ends_run`; run `pnpm --dir web exec playwright test unattended` and expect FAIL
- [x] 8.2 Add `web/src/views/Settings.vue` and its route in `web/src/router.ts` and header link in `web/src/App.vue`; the mark in `web/src/pages/PageHeader.vue`; `web/src/pages/RunBanner.vue` in `web/src/views/PageView.vue`; the calls in `web/src/api.ts`; `RunChanged` and `SettingChanged` handling in `web/src/live.ts`; all as in `design.md` D7. Verify `pnpm --dir web test` (including `no-html-sinks.test.ts`) and `pnpm --dir web exec playwright test` pass
- [x] 8.3 Run `pnpm --dir web build` and `cargo build`; expect PASS
- [x] 8.4 Commit "Add Settings, the unattended mark and the Stop banner"

## 9. Skill and Docs

Review tier: T1 (text the agent and the owner read).

- [x] 9.1 Write the failing test `skill_covers_unattended_reopen` in `crates/agent-office/tests/plugin_files.rs`; run `cargo test -p agent-office --test plugin_files` and expect FAIL
- [x] 9.2 Add the "Unattended Reopen" section to `plugin/skills/agent-office/SKILL.md` as in `design.md` D8; add to `README.md` the Settings switch, what a run may do, Stop, notifications, building the notifier (`macos/notifier/build.sh` before `service install`), switching the helper on in System Settings › Notifications (macOS may not ask; see the spike) and the M4 rollback; verify `cargo test -p agent-office --test plugin_files` passes and `claude plugin validate plugin` shows no errors
- [x] 9.3 Commit "Document unattended reopen in the skill and README"

## 10. Acceptance, Docs and Archive

Review tier: T3 for the whole branch (see `design.md` Review Focus).

- [x] 10.1 With the owner's yes for the machine changes: stop the service; back up the database with `sqlite3 agent-office.sqlite ".backup agent-office.sqlite.pre-m4-backup"` (owner-only); run `macos/notifier/build.sh`; reinstall the service from this branch with `agent-office service install`; confirm `agent-office service status` and schema version 4
- [x] 10.2 (case 8 skipped by the owner; see Acceptance) Hands-on check in the M3 test folder (plugin at project scope), each result under "Acceptance" in `design.md`: (1) setting off: an answer on a requested page of a closed terminal session starts no run; (2) turn the setting on from Settings, once with Cancel (stays off), once with Turn On; (3) the closed session reopens once, acts on the answer, and the answer is Taken; (4) republished without the request: no run; (5) session open in a terminal: no run, the hooks or `wait` deliver instead; (6) Stop during a run asked to `sleep 120`: the run ends, its answer is set aside, an answer made before Stop never runs; (7) a new question page posts a notification and clicking it opens the page; (8) S0.6 re-check: a Code-tab session in the test folder is archived in the app, a run reopens it, and on unarchiving the app shows the run's turn (if the app keeps the process alive after archiving, record that and that no run started). Record one real `sessions/<pid>.json`'s key names and its `procStart` format (values redacted) under Acceptance.
- [x] 10.3 Delete the test pages made in 10.2 (`agent-office delete`); move the M4 row in `docs/roadmap.md` to Done and update the README status line
- [x] 10.4 After branch review is clean: `openspec archive add-unattended-reopen --yes`, then `openspec validate --all --strict`; expect PASS
- [x] 10.5 Commit "Record the M4 hands-on check and archive add-unattended-reopen"

## Acceptance Commands

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
pnpm --dir web test
pnpm --dir web build
cargo build
pnpm --dir web exec playwright test
macos/notifier/build.sh
claude plugin validate plugin
openspec validate add-unattended-reopen --strict
```
