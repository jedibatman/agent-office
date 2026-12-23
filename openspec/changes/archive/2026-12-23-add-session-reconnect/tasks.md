# Tasks: Add Session Reconnect

Work each group test-first: write the failing tests, see them fail, implement, see them pass, then commit (never signed). Each test is named in a spec scenario. See `design.md` for the constraints and interfaces.

Branch review tier: **T2** (a new socket route, a command, and text that agents act on). Four reviewers.

## 0. Baseline

Review tier: T0 (no code).

- [x] 0.1 Fetch; if `origin/main` has moved, merge it with one merge commit and record it, with any branch touching the same files, under Ordering and Overlap in `design.md`. Run the Acceptance commands and record counts and any existing failure there under Baseline. In `docs/roadmap.md`, mark the row in progress. Test: `openspec validate add-session-reconnect --strict` and `sh scripts/docs/check-links.sh` pass

## 1. Store

Review tier: T1 (one read, no schema change).

- [x] 1.1 `crates/ao-core/src/model.rs` and `crates/ao-core/src/sessions.rs`: `QuietSession`, `QuietPage` and `Store::quiet_candidates`. Tests in `crates/ao-core/tests/sessions.rs`: `quiet_candidates_need_an_open_page_or_a_held_answer`, `quiet_candidates_leave_out_finished_checks`, `quiet_candidates_leave_out_an_open_run`, `quiet_candidates_mark_a_reference_that_moved_on`, `quiet_candidates_are_newest_first`

## 2. Route, Command and Message

Review tier: T2 (a wire route and the host seam).

- [x] 2.1 `crates/agent-office/src/service/agent_api.rs`: `GET /quiet-sessions`, with the wait count read after the store, logged as `route="quiet_sessions" sessions=n`. Tests in `crates/agent-office/tests/service.rs`: `quiet_sessions_route_leaves_out_connected_waits`, `quiet_sessions_route_counts_waits_after_the_read` (debug builds only), `quiet_sessions_route_is_socket_only`, `quiet_sessions_route_logs_a_count_only`
- [x] 2.2 `crates/agent-office/src/host/mod.rs`, `host/claude_code/mod.rs` and a new `host/claude_code/reconnect.rs`: `message_address` and `reconnect_message`. Unit tests in `reconnect.rs`: `reconnect_message_names_only_the_session`, `reconnect_message_trusts_the_service`, `reconnect_message_keeps_answers_and_asks_for_nothing_else`, `reconnect_message_fits_the_session`, `reconnect_address_only_for_desktop_ids`; `crates/agent-office/tests/seam.rs` still passes
- [x] 2.3 `crates/agent-office/src/cli/quiet.rs` and `cli/mod.rs`: the `quiet-sessions` command after `Answers`, with the help line "List the sessions with open pages or undelivered answers and no wait running", `RECHECK` and its override, and the caller's id from `host::session_from_env`. In `crates/agent-office/tests/cli.rs`, `cli()`, `spawn()` and the third command that drops `AGENT_OFFICE_RECONNECT_MS` drop `AGENT_OFFICE_RECHECK_MS` too; `help_text_is_unchanged` expects the new line and its wider column. Reads are counted by the route's log lines; the drop test sets the override to 8000 ms, waits for the first line, then connects with `svc.events_for`. Tests there: `quiet_sessions_prints_one_line_each`, `quiet_sessions_drops_one_that_starts_listening`, `quiet_sessions_prints_nothing_when_the_second_read_fails`, `quiet_sessions_prints_nothing_when_all_listen`, `quiet_sessions_leaves_out_the_caller`, `quiet_sessions_runs_without_a_session_id`, `quiet_sessions_give_a_reason_without_an_address`

## 3. Skill

Review tier: T2 (instructions that agents act on).

- [x] 3.1 `plugin/skills/agent-office/SKILL.md`: a Reconnect Quiet Sessions section after Unattended Reopen, so Keep a Wait Running's "next section" stays right, the reconnect message in Keep a Wait Running, and "reconnect my sessions" in the skill's description so it loads for that request. Tests in `crates/agent-office/tests/plugin_files.rs`: `skill_covers_reconnecting_sessions`, `skill_names_the_apps_session_tools`, `skill_covers_the_reconnect_report`, `skill_covers_rows_that_mislead`, `skill_covers_failed_reconnect_sends`, `skill_covers_getting_a_reconnect_message`

## 4. Docs

Review tier: T1.

- [x] 4.1 `docs/architecture/concepts.md`: Reconnect beside Wake, in neutral terms. `docs/architecture/bindings/agent-host/README.md`: an optional capability, Session Messaging (a way for one Agent Session to start a turn in another by its reference; without it the owner restarts each wait by opening the session). `claude-code.md`: its term and row, saying that the app's session tools are undocumented
- [x] 4.2 `docs/architecture/flows.md`: a short Reconnect a Quiet Session flow. `runtime.md`: the command in the process table, and the override beside the others. `security.md`: what the route lists, and why the message holds no text written by agents. `docs/guide.md`: how to ask for a reconnect, what the report means and what to do for sessions it couldn't reach. `docs/decisions/0002-wake-by-session-push.md`: a dated note that the first route is built here and that D2 widens its rule
- [x] 4.3 Test for the group: `sh scripts/docs/check-links.sh` passes

## 5. Acceptance

- [x] 5.1 Run and record in `design.md`:
  - `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
  - `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build`, then `cargo build`
  - `pnpm --dir web e2e` (nothing in `web/` changes; it guards the service)
  - `sh scripts/docs/check-links.sh`
  - `openspec validate add-session-reconnect --strict`

After the merge, on the installed release (tracked in the roadmap, not here): the Hands-On Check in `design.md`.
