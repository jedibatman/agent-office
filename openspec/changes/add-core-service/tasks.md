# Tasks: Add Core Service (M1)

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Every test uses a temporary home and port 0. See `design.md` for interfaces and decisions.

## 1. Workspace, Model and Database

Review tier: T3 (the initial schema and its migrations; layers-and-lenses default pattern).

- [x] 1.1 Create the workspace (`Cargo.toml`, `rust-toolchain.toml`) and the `ao-core` crate with `model.rs`, `db.rs`, `error.rs` and `migrations/0001_init.sql`; verify `cargo build --workspace` succeeds
- [x] 1.2 Write the failing tests in `crates/ao-core/tests/db.rs`: `open_creates_schema_v1`, `open_uses_wal_and_busy_timeout`, `open_is_idempotent`, `error_codes_are_stable` (every `Error` maps to a fixed lowercase code string); run `cargo test -p ao-core --test db` and expect FAIL
- [x] 1.3 Implement the model types, the `Error` enum with stable codes, `open()` with WAL and `busy_timeout` 5000 ms, and the migration runner (`PRAGMA user_version`, migrations embedded with `include_str!` and applied in order) creating the full schema in `design.md` D1; verify `cargo test -p ao-core --test db` passes
- [x] 1.4 Run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [x] 1.5 Commit "Add workspace, core model and database"

## 2. Pages, Shapes and State

Review tier: T2 (take-over repoints held answers to a new session at once, while claimed answers stay with the old claim; its event comes in group 4).

- [x] 2.1 Add adapted copies of the owner's it-pages examples to `crates/ao-core/tests/fixtures/`, one file per page type (including `options.json` and a report example `report.json`), each laid out as `{type, title, data, state}` with `state` optional; verify there is one fixture per page type
- [x] 2.2 Write the failing tests in `crates/ao-core/tests/pages.rs`: `publish_new_page_is_version_1_with_seeded_state` (state revision 1), `publishes_every_adapted_it_pages_example`, `republish_work_page_keeps_state`, `republish_reopens_closed_question_page` (`closed`, `result` and `status` are cleared and the revision bumps), `create_only_on_existing_page_is_exists`, `publish_from_other_session_takes_over_and_repoints`, `keeps_last_10_versions`, `rejects_data_over_512_kib_without_partial_write` (`TooLarge{what:"bytes"}`), `rejects_depth_over_32` (`TooLarge{what:"depth"}`), `rejects_more_than_20000_nodes` (`TooLarge{what:"nodes"}`), `rejects_state_over_512_kib`, `rejects_options_with_duplicate_ids`, `rejects_missing_required_field_names_path` (`InvalidData{path:"questions[0].options"}`), `report_requires_format`, `rejects_title_over_200_chars`, `rejects_url_with_disallowed_scheme` (`InvalidData{path}` for a `url` or `pageUrl` that isn't http, https or mailto), `rejects_check_step_with_unknown_state`, `defaults_are_applied_in_validation_not_stored`, `pages_lists_every_page`, `patch_state_merges_and_bumps_revision`, `patch_state_with_stale_if_revision_fails` (asserts `RevisionMismatch{current}`), `null_in_patch_deletes_work_row_only` (the other rows stay), `patch_state_rejecting_bad_shape_writes_nothing`, `republish_with_different_type_is_refused`, `unattended_request_is_kept_across_republish`, `state_seed_with_explicit_nulls_uses_defaults`; run `cargo test -p ao-core --test pages` and expect FAIL
- [x] 2.3 Implement `crates/ao-core/src/shapes.rs` (per-type serde structs and validation from `design.md` D2; depth and node count checked before parsing into the typed shape; link-scheme check; defaults applied in validation, data stored as published), `crates/ao-core/src/store.rs` (the `Store` holding the connection; no event bus yet) and `crates/ao-core/src/pages.rs` (`publish`, `page`, `pages`, `patch_state`, each in one transaction; the session row inserted or updated on publish; take-over repoints held answers and claimed answers keep their claim (owner decision 12/3/2026), with no event yet); verify `cargo test -p ao-core --test pages` passes
- [x] 2.4 Commit "Add pages, shapes and state"

## 3. Answers and Their State Machine

Review tier: T3 (the unattended claim filter is an authorization gate; also the answer state machine and claim fencing).

- [x] 3.1 Write the failing tests in `crates/ao-core/tests/answers.rs`: `transition_table` (drives every cell of the table in `design.md` D3 from a list), `submit_answer_to_old_version_is_stale`, `message_to_old_version_is_accepted`, `resubmit_identical_returns_same_id_even_after_republish`, `resubmit_different_payload_is_client_id_reused`, `message_over_4000_chars_rejected`, `answer_over_32_kib_rejected`, `answer_ids_must_exist_in_current_version`, `rejects_payload_that_does_not_match_type`, `rejects_verdict_outside_allowed_values`, `decision_choice_must_be_listed`, `other_refused_when_question_disallows_it`, `unanswered_required_question_refused_unless_allow_partial`, `comment_kind_only_on_report_pages`, `comment_quote_over_500_chars_rejected`, `message_to_pruned_version_is_version_gone`, `held_count_ignores_claimed`, `held_summary_lists_pages_with_held_answers`, `answers_for_page_lists_every_status`, `claim_orders_by_seq`, `late_ack_after_reclaim_is_refused`, `batch_ack_with_one_lost_lease_acks_the_rest`, `open_run_filters_claim_to_confirmed_person_made_answers`, `close_open_runs_lifts_the_filter`, `answer_kind_to_checks_page_is_refused`, `stale_release_does_not_free_new_claim`, `renew_extends_lease`, `expired_lease_returns_to_held`, `takeover_repoints_held_answers`, `waiting_on_you_ignores_messages_closed_pages_and_nonquestion_types`, `prune_removes_only_old_taken_and_set_aside`; run `cargo test -p ao-core --test answers` and expect FAIL
- [x] 3.2 Implement `crates/ao-core/src/answers.rs` as specified in `design.md` D3: `submit_answer` (submit rules in order), `claim` (IMMEDIATE transaction, per-row hex tokens, sorted by `seq`, unattended filter), per-item batch `renew`, `ack`, `release`, `set_aside`, plus `expire_leases`, `held_count`, `held_summary`, `answers_for_page`, `waiting_on_you`, `prune` and `close_open_runs`; verify `cargo test -p ao-core --test answers` passes
- [x] 3.3 Commit "Add answers with fenced claims"

## 4. Change Events and Catch-Up

Review tier: T2 (the event model and catch-up).

- [x] 4.1 Write the failing tests in `crates/ao-core/tests/events.rs`: `publish_emits_page_changed_after_commit`, `failed_publish_emits_nothing`, `submit_claim_ack_emit_answer_changed_with_session`, `lease_expiry_emits_answer_changed`, `snapshot_position_plus_events_has_no_gap`, `seq_strictly_increases`, `takeover_emits_answer_changed_with_new_session`, `page_carries_boot_and_seq`, `reopened_store_has_new_boot_and_seq_from_1`; run `cargo test -p ao-core --test events` and expect FAIL
- [x] 4.2 Create `crates/ao-core/src/events.rs` (`Event`, `Envelope`, `EventBus`) and modify `crates/ao-core/src/store.rs` (from Task 2) to add the bus: queue events inside a transaction and send them only after commit, with a broadcast channel of capacity 1024, `subscribe()`, `position()` and `snapshot()`; add `(boot, seq)` to `page()`; add the take-over `AnswerChanged` event per repointed answer; verify `cargo test -p ao-core --test events` passes
- [x] 4.3 Commit "Add change events with catch-up"

## 5. Service, Socket and Agent API

Review tier: T3 (socket authentication; also the agent API and the events stream).

- [x] 5.1 Write the failing tests in `crates/agent-office/tests/service.rs`: `request_without_token_is_401`, `wrong_token_is_401`, `publish_then_get_over_socket`, `socket_submit_is_never_person_made`, `claim_renew_ack_over_socket`, `events_stream_delivers_page_changed`, `lagged_subscriber_gets_resync`, `socket_and_home_permissions_are_owner_only`, `long_home_path_fails_with_named_limit`, `second_service_refuses_to_start`, `port_zero_writes_actual_port`, `healthz_answers_while_store_is_busy` (hold the store thread with a test hook), `concurrent_claimers_get_each_answer_once` (submit 50 answers, then run 8 concurrent clients that each loop claim → ack until a claim comes back empty; together they ack all 50 ids, with no duplicates), `failing_publish_logs_no_content`, `startup_closes_open_runs` (an open run left in the database is closed with outcome `service-restarted` before the first request is served), `token_changes_on_restart`, `unknown_page_is_404_not_found`, `stale_socket_is_replaced_on_start`, `test_hooks_are_off_in_release_builds` (a `#[cfg(not(debug_assertions))]` test, run in the acceptance step with `cargo test --release`: a service started with `AGENT_OFFICE_TEST_HOOKS=1` ignores the hold hook), `held_route_returns_count_and_pages`, `get_pages_lists_summaries_over_socket`, `error_codes_map_to_http_status`; run `cargo test -p agent-office --test service` and expect FAIL
- [x] 5.2 Implement `crates/agent-office/src/paths.rs` (home, `socket_path(home)` returning `SocketPathTooLong{len, max: 103}`, `service.json`) and `crates/agent-office/src/service/{mod.rs,lock.rs,auth.rs,agent_api.rs,store_thread.rs}` per `design.md` D5: the start-up order (with step 6a, `close_open_runs` first on the store thread), the same-user check plus `X-Agent-Office-Token` (constant-time), the socket routes, TCP `/healthz` only, `{code, detail}` errors with the error-to-HTTP-status table, snake_case JSON, axum 0.8 on a `UnixListener` and a `TcpListener`, the store on one `std::thread` behind an mpsc channel with oneshot replies, and test hooks behind `AGENT_OFFICE_TEST_HOOKS=1` in debug builds only; verify `cargo test -p agent-office --test service` passes
- [x] 5.3 Code-review check (no automated test): a peer with a different user id gets 401 (`getpeereid`), and nothing in the service, `wait` or the hooks' path polls the store. Service half confirmed by the group 5 reviewer (12/3/2026): getpeereid + token on every socket route incl. fallbacks; nothing in the service polls. The `wait`/hooks half is carried to the group 6 review.
- [x] 5.4 Commit "Add service with fenced socket API and events"

## 6. CLI

Review tier: T3 (the client carries the socket token; `take` drives claim, renew, ack and release; `wait` re-reads the token after a restart).

- [x] 6.1 Write the failing tests in `crates/agent-office/tests/cli.rs` (uses `assert_cmd`; spawns a service on a temp home): `publish_prints_version`, `publish_create_only_conflict_exits_3_with_exists`, `answer_then_take_prints_and_acks`, `take_when_stdout_closed_releases`, `wait_returns_immediately_when_already_held`, `wait_returns_on_new_answer`, `wait_times_out_quietly`, `wait_does_not_claim`, `wait_survives_service_restart`, `missing_session_exits_2`, `invalid_type_exits_2_with_choices`, `answers_lists_held_pages`, `state_prints_revision`, `answer_prints_id_and_is_not_person_made`, `wait_exits_4_when_service_stays_down`, `publish_request_unattended_records_requested_version`, `take_defaults_to_max_8`, `service_error_exits_1` (uses the fail-next-store-call hook), and from the group 6 review `answer_comment_with_anchor`, `take_exits_0_when_ack_fails`, `closed_stderr_does_not_panic`, `wait_sees_answer_held_while_disconnected`; run `cargo test -p agent-office --test cli` and expect FAIL
- [x] 6.2 Implement `crates/agent-office/src/main.rs` (clap entry) and `crates/agent-office/src/cli/{mod.rs,client.rs,publish.rs,state.rs,answer.rs,take.rs,wait.rs}` per `design.md` D6: context discovery, hyper over a `UnixStream` with a 10 s timeout (not for `/events`) and the token file, snake_case output, `take --max` default 8, `wait` with no `--timeout` waiting forever, `--client-id` defaulting to a generated ULID, the `publish`, `state`, `answer`, `take`, `wait` and `answers` commands, and exit codes 0 ok, 1 service error (5xx), 2 usage, 3 refused (`{code}` on stderr), 4 service unreachable; verify `cargo test -p agent-office --test cli` passes
- [x] 6.3 Commit "Add CLI: publish, state, answer, take, wait"

- [x] Carried from 5.3: the group 6 review confirms that nothing in `wait` or the hooks' path polls the store. Confirmed by the group 6 reviewer (12/3/2026): wait and the CLI are event-driven; only connection retries while the service is down.

## 7. Launchd and Status

Review tier: T3 (installer code: launchd install and uninstall; also lock-based status).

- [x] 7.1 Write the failing tests in `crates/agent-office/tests/launchd.rs` (they never call `launchctl` and never write under the real `~/Library` or `~/.local/bin`): `plist_has_label_runatload_keepalive_throttle_and_logs` (calls the pure `launchd::render_plist(home, logs)`), `status_without_lock_holder_is_not_running` (even with a stale `service.json` whose pid has been reused), `status_with_lock_and_ping_ok_is_running`, `status_with_lock_and_slow_ping_is_running_slow`; run `cargo test -p agent-office --test launchd` and expect FAIL
- [x] 7.2 Implement `crates/agent-office/src/launchd.rs` and `crates/agent-office/src/cli/service.rs` per `design.md` D7 (`render_plist`, `install` with copy-to-temp-then-rename, `uninstall` that removes the plist, the `~/.local/bin` symlink only if it points to our binary, and `<home>/bin` but never the database, `run`, `status`), using `std::process::Command` for `launchctl`; verify `cargo test -p agent-office --test launchd` passes
- [x] 7.3 Code-review check (now also covered by tests): install writes the binary to a temp file in `<home>/bin/` and renames it into place, and uninstall leaves a `~/.local/bin/agent-office` symlink that points elsewhere; record the reviewer's confirmation. Confirmed by the group 7 reviewer (12/3/2026): install writes <home>/bin/agent-office via temp file + rename; uninstall leaves a link that points elsewhere.
- [ ] 7.4 Manual verification: `cargo build --release`, then `target/release/agent-office service install`; verify `service status` says "running"; run `service install` a second time (manual check: install twice) and verify it succeeds with one running service
- [ ] 7.5 Manual verification: publish an options page from the adapted fixture in `crates/ao-core/tests/fixtures/options.json`; run `agent-office wait --timeout 60` in a second shell; run `agent-office answer …`; verify the `wait` exits with `{"held":1}` and `take` prints the answer once
- [ ] 7.6 Manual verification: uninstall; verify `service status` says "not running", the plist, the `~/.local/bin/agent-office` symlink and `<home>/bin` are gone, and the database is still in the home
- [x] 7.7 Commit "Add launchd install and status"

## 8. M1 Acceptance

Review tier: T3 for the integration review of the whole change (it includes schema, socket auth and installer code), ending with "Human approval required".

- [x] 8.1 Run `cargo test --workspace`, `cargo test --release -p agent-office --test service`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; all pass (at 0459630: 184 workspace tests, 30 release service tests plus 1 ignored helper, clippy and fmt clean)
- [ ] 8.2 Confirm the Task 7 manual check (7.4–7.6) has been done and record the result
- [x] 8.3 Measure idle memory with `ps -o rss` one minute after start; verify it is under 30 MB (3.9 MB RSS at 60 s, release build, temp home)
- [ ] 8.4 With every CPU core saturated by a load generator, verify `/healthz` answers within 1 s

## Workflow Follow-Up

- Archive this change after review (the owner signed off on the token file on 12/3/2026); its specs become the main specs.
