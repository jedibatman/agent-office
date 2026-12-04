# Tasks: Add Claude Code Plugin (M3)

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Every test uses a temporary home and port 0. See `design.md` for interfaces and decisions.

## 1. Session Tracking in the Store

Review tier: T3 (schema migration).

- [x] 1.1 Write the failing tests in `crates/ao-core/tests/sessions.rs`: `hook_event_registers_new_session`, `user_prompt_submit_sets_busy`, `stop_idle_sets_idle`, `session_start_from_compact_keeps_turn`, `unknown_hook_event_is_refused`, `record_hook_refuses_bad_session_or_relative_folder`, `busy_turn_without_hook_for_30_min_reads_idle` (busy at `now - 1_800_001` reads idle; at `now - 1_800_000` reads busy), `session_status_reports_pages_and_held`, `session_status_unknown_is_not_found`, `new_session_in_same_folder_gets_no_old_answers`; in `crates/ao-core/tests/db.rs`, add `migration_0002_adds_turn_columns` and update `open_creates_schema_v1` and `open_is_idempotent` to expect version 2 and the new `sessions` columns; run `cargo test -p ao-core --test sessions --test db` and expect FAIL
- [x] 1.2 Add `crates/ao-core/src/migrations/0002_session_turns.sql` and register it in the migration runner; implement `crates/ao-core/src/sessions.rs` as in `design.md` D1; verify `cargo test -p ao-core` passes (all M1 tests included)
- [x] 1.3 Run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [x] 1.4 Commit "Track session hook activity and turn state"

## 2. Session Routes and Connected Waits

Review tier: T2 (new authenticated routes and a connection-lifetime count).

- [x] 2.1 Write the failing tests in `crates/agent-office/tests/service.rs`: `session_routes_over_socket`, `post_session_hook_refuses_bad_fields`, `get_session_unknown_is_404`, `events_with_bad_session_is_422`, `events_without_session_counts_for_none`, `waiting_counts_events_subscriber_with_session`, `waiting_drops_when_subscriber_disconnects`, `waiting_is_zero_after_service_restart`; run `cargo test -p agent-office --test service` and expect FAIL
- [x] 2.2 Add `crates/agent-office/src/service/waiters.rs` and, in `crates/agent-office/src/service/agent_api.rs`, the routes `POST /sessions/hook`, `GET /sessions/{id}` and `GET /events?session=` with a 15 s keep-alive, as in `design.md` D2; verify `cargo test -p agent-office --test service` passes
- [x] 2.3 Run clippy and fmt as in 1.3; expect PASS
- [x] 2.4 Commit "Add session routes and count connected waits"

## 3. Hook Command and Wait Session

Review tier: T3 (exactly-once delivery through hooks that run in every session with the plugin).

- [x] 3.1 Write the failing tests in `crates/agent-office/tests/hooks.rs`: `hook_fails_open_when_service_down`, `hook_ignores_bad_stdin`, `hook_gives_up_before_writing_on_slow_service` (hold the store 20 s with `/test-hooks/hold-store`), `hook_gives_up_after_claiming_before_release` and `hook_ack_gives_up_after_3s` (delay requests with `/test-hooks/delay-requests`), `hook_unknown_event_exits_0`, `hook_prefers_stdin_session_id`, `hook_records_project_dir_as_folder`, `post_tool_use_delivers_held_as_context`, `user_prompt_submit_delivers_held_as_context`, `post_tool_use_in_subagent_delivers_nothing`, `hook_releases_when_stdout_closed`, `hook_exits_0_when_ack_fails` (the M1 `take_exits_0_when_ack_fails` method: fill the stdout pipe, stop the service, then drain; assert the drained output holds the id and the answer is not Taken), `hook_and_take_race_delivers_each_answer_once`, `hook_caps_output_and_releases_rest`, `hook_names_oversized_answer_and_releases_it`, `session_start_records_and_takes_nothing`, `session_start_prints_nothing_for_new_session`, `stop_blocks_with_held_answers`, `stop_does_not_block_twice`, `stop_nudges_wait_when_none_connected`, `stop_is_quiet_when_wait_connected`, `stop_is_quiet_for_session_without_pages`, `stop_is_quiet_for_unknown_session`; in `crates/agent-office/tests/cli.rs`: `wait_subscribes_with_its_session`, `waiting_counts_again_after_wait_reconnects`, `killed_wait_leaves_answer_held`; run `cargo test -p agent-office --test hooks --test cli` and expect FAIL
- [x] 3.2 Add `Client::with_timeout` and `Client::events_for` in `crates/agent-office/src/cli/client.rs`; move the claim–write–ack sequence in `crates/agent-office/src/cli/take.rs` into `claim_write_ack` (D3) with `take` using it; use `events_for` in `crates/agent-office/src/cli/wait.rs` for the first subscribe and every reconnect; verify every M1 `take_*` and `wait_*` test in `crates/agent-office/tests/cli.rs` still passes
- [x] 3.3 Implement `crates/agent-office/src/cli/hook.rs` and register `hook` in `crates/agent-office/src/cli/mod.rs` as in `design.md` D3; verify `cargo test -p agent-office` passes
- [x] 3.4 Run clippy and fmt as in 1.3; expect PASS
- [x] 3.5 Commit "Add the hook command and name the session in wait"

## 4. Plugin, Skill and Install Steps

Review tier: T2 (`hooks.json` runs in every session where the plugin is installed).

- [x] 4.1 Write the failing tests in `crates/agent-office/tests/plugin_files.rs`: `plugin_hooks_run_the_hook_command`, `marketplace_lists_the_plugin`, `skill_covers_every_page_type` (every page type in `ao_core`'s type list appears in the skill), `skill_states_required_rules`, `readme_gives_project_scope_install`; run `cargo test -p agent-office --test plugin_files` and expect FAIL
- [x] 4.2 Add `plugin/.claude-plugin/plugin.json`, `plugin/hooks/hooks.json`, `plugin/skills/agent-office/SKILL.md` and `.claude-plugin/marketplace.json` as in `design.md` D4; add an "Install the Claude Code Plugin (Test Folder)" section to `README.md`; verify `cargo test -p agent-office --test plugin_files` passes
- [x] 4.3 Run `claude plugin validate plugin`; expect no errors
- [x] 4.4 Commit "Add the Claude Code plugin and skill"

## 5. Acceptance, Docs and Archive

Review tier: T1 (docs and a manual check; machine changes ask the owner first).

- [x] 5.1 With the owner's yes for the machine changes: stop the service (`agent-office service uninstall` keeps the data) and back up the database with SQLite's own copy, which includes the write-ahead log (in the service's home: `sqlite3 agent-office.sqlite ".backup agent-office.sqlite.m2-backup"`), noting the backup in the acceptance notes; then reinstall the service from this branch (`agent-office service install`), make a test folder outside the repo, and install the plugin there at project scope (D4); verify `claude plugin list` in that folder shows `agent-office`
- [x] 5.2 In a Code-tab session opened in the test folder, have the agent publish a page and append each answer id it acts on to a log file in the test folder. Answer it: while the session is busy (delivered by PostToolUse or Stop); while it is idle with a background `wait` running (woken in under 5 s, 5 rounds); while idle with no wait (delivered on the next message); and once during a subagent's tool call (delivered to the main agent, not the subagent). Verify the log has every answer id exactly once and `agent-office answers` reports none held; record the results in `design.md` under an "Acceptance" heading; then mark the test page done (a `checks` page has no `closed` field, so set its `status`) so it doesn't look like live work
- [x] 5.3 Update `docs/roadmap.md` (M3 row: done; archived with M0) and the `README.md` status; verify both name M3 as done
- [x] 5.4 Verify `openspec validate add-wake-spike --strict` passes with the `session-wake` changes made on this branch (fallback removed, "Hook Delivery Points" matching D3, test names on its scenarios)
- [x] 5.5 Bring in `main` if M2 merged first (one merge commit), then archive both changes: `openspec archive add-wake-spike --yes` and `openspec archive add-claude-code-plugin --yes`; verify `openspec validate --all --strict` passes and `openspec/specs/` has `session-wake`, `session-tracking` and `claude-code-plugin`
- [x] 5.6 Commit "Archive M0 and M3"

## Acceptance Commands

- `cargo test --workspace`
- `cargo test --release -p agent-office --test service`
- `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`
- `openspec validate --all --strict`
- `claude plugin validate plugin`
