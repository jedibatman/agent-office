# Tasks: Add Claude Code Plugin (M3)

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Every test uses a temporary home and port 0. See `design.md` for interfaces and decisions.

## 1. Session Tracking in the Store

Review tier: T3 (schema migration).

- [ ] 1.1 Write the failing tests in `crates/ao-core/tests/sessions.rs`: `migration_0002_adds_turn_columns` (a v1 database opens as v2; existing session rows read `turn = 'idle'`, `last_hook_ms` NULL), `hook_event_registers_new_session`, `user_prompt_submit_sets_busy`, `stop_idle_sets_idle`, `unknown_hook_event_is_refused` (`HookEvent::parse("pre_compact")` is `InvalidData{path:"event"}`), `record_hook_refuses_bad_session_or_relative_folder`, `busy_turn_without_hook_for_30_min_reads_idle` (busy at `now - 1_800_001` reads idle; at `now - 1_800_000` reads busy), `session_status_reports_pages_and_held`, `session_status_unknown_is_not_found`, `new_session_in_same_folder_gets_no_old_answers` (B's claim returns nothing; A's answer is still Held); run `cargo test -p ao-core --test sessions` and expect FAIL
- [ ] 1.2 Add `crates/ao-core/src/migrations/0002_session_turns.sql` and register it in the migration runner; implement `crates/ao-core/src/sessions.rs` (`HookEvent`, `Turn`, `SessionStatus`, `STALE_TURN_MS`, `Store::record_hook`, `Store::session_status` as in `design.md` D1); verify `cargo test -p ao-core` passes (all M1 tests included)
- [ ] 1.3 Run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [ ] 1.4 Commit "Track session hook activity and turn state"

## 2. Session Routes and Connected Waits

Review tier: T2 (a new authenticated route and a connection-lifetime count).

- [ ] 2.1 Write the failing tests in `crates/agent-office/tests/service.rs`: `session_routes_over_socket`, `post_session_hook_refuses_bad_fields` (422 `invalid_data` naming `session`, `folder`, `config_dir` or `event`), `get_session_unknown_is_404`, `waiting_counts_events_subscriber_with_session`, `waiting_drops_when_subscriber_disconnects`, `events_without_session_counts_for_none`, `events_with_bad_session_is_422`, `waiting_is_zero_after_service_restart`; run `cargo test -p agent-office --test service` and expect FAIL
- [ ] 2.2 Add `crates/agent-office/src/service/waiters.rs` (`Waiters` with a drop guard) and the routes `POST /sessions/hook`, `GET /sessions/{id}` and `GET /events?session=` in `crates/agent-office/src/service/agent_api.rs` as in `design.md` D2; verify `cargo test -p agent-office --test service` passes
- [ ] 2.3 Run clippy and fmt as in 1.3; expect PASS
- [ ] 2.4 Commit "Add session routes and count connected waits"

## 3. Hook Command and Wait Session

Review tier: T3 (exactly-once delivery through hooks that run in every session with the plugin).

- [ ] 3.1 Write the failing tests in `crates/agent-office/tests/hooks.rs`: `hook_fails_open_when_service_down`, `hook_ignores_bad_stdin`, `hook_prefers_stdin_session_id`, `post_tool_use_delivers_held_as_context`, `user_prompt_submit_delivers_held_as_context`, `hook_releases_when_stdout_closed`, `hook_exits_0_when_ack_fails` (using the M1 debug-build store hooks), `hook_caps_output_and_releases_rest` (eight answers of 3,000 characters: text ≤ 9,000, the delivered ones Taken, the rest Held, overflow line last), `hook_names_oversized_answer_and_releases_it`, `session_start_records_and_takes_nothing`, `session_start_prints_nothing_for_new_session`, `stop_blocks_with_held_answers`, `stop_does_not_block_twice`, `stop_nudges_wait_when_none_connected`, `stop_is_quiet_when_wait_connected`, `stop_is_quiet_for_session_without_pages`, `hook_and_take_race_delivers_each_answer_once` (a hook and `take` run at once against 8 held answers: every id appears exactly once across both outputs); and in `crates/agent-office/tests/cli.rs`: `wait_subscribes_with_its_session`; run `cargo test -p agent-office --test hooks --test cli` and expect FAIL
- [ ] 3.2 Move the claim–write–ack sequence in `crates/agent-office/src/cli/take.rs` into `claim_write_ack` (D3) with `take` using it unchanged; verify the M1 `take_*` tests in `crates/agent-office/tests/cli.rs` still pass
- [ ] 3.3 Implement `crates/agent-office/src/cli/hook.rs` and register `hook` in `crates/agent-office/src/cli/mod.rs` as in `design.md` D3; add `Client::events_for(session)` in `crates/agent-office/src/cli/client.rs` and use it in `crates/agent-office/src/cli/wait.rs`; verify `cargo test -p agent-office` passes
- [ ] 3.4 Run clippy and fmt as in 1.3; expect PASS
- [ ] 3.5 Commit "Add the hook command and name the session in wait"

## 4. Plugin, Skill and Install Steps

Review tier: T1 (static files and docs; the hook logic is group 3).

- [ ] 4.1 Write the failing tests in `crates/agent-office/tests/plugin_files.rs`: `plugin_hooks_run_the_hook_command`, `marketplace_lists_the_plugin`, `skill_covers_every_page_type` (every page type in `ao_core`'s type list appears in the skill), `skill_states_required_rules`, `readme_gives_project_scope_install`; run `cargo test -p agent-office --test plugin_files` and expect FAIL
- [ ] 4.2 Add `plugin/.claude-plugin/plugin.json`, `plugin/hooks/hooks.json`, `plugin/skills/agent-office/SKILL.md` and `.claude-plugin/marketplace.json` as in `design.md` D4; add an "Install the Claude Code Plugin (Test Folder)" section to `README.md`; verify `cargo test -p agent-office --test plugin_files` passes
- [ ] 4.3 Run `claude plugin validate plugin`; expect no errors
- [ ] 4.4 Commit "Add the Claude Code plugin and skill"

## 5. Acceptance, Docs and Archive

Review tier: T1 (docs and a manual check; installs ask the owner first).

- [ ] 5.1 With the owner's yes for the machine changes: rebuild and reinstall the service (`agent-office service install`), make a test folder outside the repo, and install the plugin there at project scope (D4); verify `claude plugin list` in that folder shows `agent-office`
- [ ] 5.2 In a Code-tab session opened in the test folder, publish a page and answer it three ways: while the session is busy (delivered by PostToolUse or Stop), while it is idle with a background `wait` running (woken in under 5 s, 5 rounds), and while idle with no wait (delivered on the next message by UserPromptSubmit); verify each answer is acted on once and `agent-office answers` reports none held afterwards; record the results in `design.md` under an "Acceptance" heading
- [ ] 5.3 Update `docs/roadmap.md` (M3 row: done; archived with M0) and `README.md` status; verify both name M3 as done
- [ ] 5.4 In `openspec/changes/add-wake-spike/specs/session-wake/spec.md`, delete the requirement "Honest Fallback When the Decision Names the Fallback" (decision 0001 names a mechanism) and tick `add-wake-spike` task 5.5; verify `openspec validate add-wake-spike --strict` passes
- [ ] 5.5 Archive both changes: `openspec archive add-wake-spike --yes` and `openspec archive add-claude-code-plugin --yes`; verify `openspec validate --all --strict` passes and `openspec/specs/` has `session-wake`, `session-tracking` and `claude-code-plugin`
- [ ] 5.6 Commit "Archive M0 and M3"

## Acceptance Commands

- `cargo test --workspace`
- `cargo test --release -p agent-office --test service`
- `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`
- `openspec validate --all --strict`
- `claude plugin validate plugin`
