# Tasks: Add Open in Claude

Work each group test-first: write the failing tests, see them fail, implement, see them pass, then commit (never signed). Each test is named in a spec scenario or below. See `design.md` for the constraints and interfaces.

Branch review tier: **T3** (a schema migration). Six reviewers and a verifier, ending in "Human approval required" for `crates/ao-core/src/migrations/0010_host_ref.sql` and `crates/ao-core/src/db.rs`; the owner's approval of the PR page covers it.

## 0. Baseline and the Link

Review tier: T0 (no code).

- [x] 0.1 Fetch; if `origin/main` has moved past `868c703`, merge it with one merge commit. Recheck that migration 10 is free and record both, with any branch touching the same files, under Ordering and Overlap in `design.md`. Test: `openspec validate add-open-in-claude --strict` passes
- [x] 0.2 With the owner's OK for the moment, since it switches their Claude window: run `osascript` with `open location` on stdin for the link of an open session, an archived test session and an unknown id, reading the app's window layout after each, and end on the session the owner was in. Record the results under Context in `design.md`. If the open session isn't brought up, or either other case changes anything beyond what is shown, stop and ask the owner. Test: `design.md` has a result for all three
- [x] 0.3 Run the Acceptance commands on the untouched branch and record counts and any existing failure in `design.md` under a Baseline heading. In `docs/roadmap.md`, mark the row in progress. Test: `sh scripts/docs/check-links.sh` passes

## 1. Store

Review tier: T3 (migration).

- [x] 1.1 `crates/ao-core/src/migrations/0010_host_ref.sql` adds the nullable text column `sessions.host_ref`; register it in `crates/ao-core/src/db.rs`. Tests in `crates/ao-core/tests/db.rs`: new `migration_10_adds_host_ref_and_keeps_rows` (a schema 9 database with sessions and pages opens at 10 with every row intact and `host_ref` null), and the existing version checks move to 10, with `host_ref` added to the `sessions` columns in `open_creates_schema_v1`
- [x] 1.2 `crates/ao-core/src/sessions.rs`: `record_signal` takes `host_ref`, checks it, stores it, keeps the stored one when missing, and sends `SessionChanged` when it changes. Tests in `crates/ao-core/tests/sessions.rs`: `signal_records_and_keeps_host_ref`, `signal_refuses_bad_host_ref`, `host_ref_change_sends_session_changed`
- [x] 1.3 `crates/ao-core/src/store.rs`, `model.rs` and `sessions.rs`: `OpenLabelRule`, `set_open_label_rule`, `OwnerStatus.open_label` and `page_host_ref`. Tests in `crates/ao-core/tests/sessions.rs`: `owner_status_reports_open_label_from_rule`, `page_host_ref_reads_the_owning_session`

## 2. Host Binding, Hook and Route

Review tier: T2 (a wire field, a route and a trait change).

- [x] 2.1 `crates/agent-office/src/host/mod.rs`, `host/claude_code/mod.rs` and `host/claude_code/env.rs`: `SessionLink`, `session_link`, `open_label_rule` and `host_ref`; `crates/agent-office/src/service/store_thread.rs` sets the rule at start; the test host in `service/runner.rs` implements both. Unit tests in `host/claude_code/mod.rs`: `session_link_only_for_desktop_ids`; `crates/agent-office/tests/seam.rs` still passes
- [x] 2.2 `crates/agent-office/src/service/agent_api.rs` accepts `host_ref`, and `host/claude_code/hook.rs` sends it. Every hook a test starts has `CLAUDE_CODE_HOST_SESSION_ID` removed (`hook_cmd`, `FakeService::run` and `hook_unknown_event_exits_0` in `crates/agent-office/tests/hooks.rs`, `prompt_hook` in `crates/agent-office/tests/runner.rs`, and the services started by `spawn_service_from` in `crates/agent-office/tests/common/mod.rs` and `env()` in `web/e2e/harness.ts`), so tests run from a desktop session don't inherit one. Tests: `hook_sends_desktop_session_id` and `hook_leaves_out_an_odd_desktop_id` in `crates/agent-office/tests/hooks.rs`, `signal_route_takes_host_ref` in `crates/agent-office/tests/service.rs`
- [x] 2.3 Move the launcher from `crates/agent-office/src/cli/open.rs` to `crates/agent-office/src/launcher.rs` (D8), with its URL unit test, and refuse to start anything with test hooks on and no opener set. The choice of opener is a pure function of its variables, as `UpdateConfig::from_vars` is, so its test sets no process environment. Tests: `test_hooks_without_opener_start_nothing` in `launcher.rs`; `open_with_test_hooks_and_no_opener_starts_nothing` in `crates/agent-office/tests/cli.rs`; every existing `open` test in `crates/agent-office/tests/cli.rs` passes unchanged
- [x] 2.4 `crates/agent-office/src/service/browser_api.rs`: the route and `OpenSessionError` (D7), with the host reached through `AppState.host` (`service/agent_api.rs`, set in `service/mod.rs`). Tests in `crates/agent-office/tests/browser_api.rs`, with `AGENT_OFFICE_TEST_OPENER` recording its stdin: `api_open_session_launches_the_owners_link`, `api_open_session_without_link_is_409`, `api_open_session_reports_a_failed_launch`, `api_open_session_needs_paired_session_and_origin`, `api_open_session_logs_page_id_only`, `api_open_session_logs_after_a_disconnect`, `api_open_session_never_launches_a_malformed_reference`, `api_owner_status_has_label_and_no_reference`; and the owner keys asserted in `api_pages_includes_owner_sessions`, `api_page_includes_owner` and `api_page_previews_has_no_answers_tokens_or_folders` gain `open_label`
- [x] 2.5 `crates/agent-office/src/host/claude_code/resume.rs`: a reopened run doesn't inherit the service's `CLAUDE_CODE_HOST_SESSION_ID` (D5). Unit test: `resume_command_drops_the_desktop_session_id`

## 3. Page, Rows and Cards

Review tier: T1.

- [x] 3.1 `web/src/types.ts` gets `open_label`, `web/src/api.ts` gets `openSession`, and `web/src/agent/openSession.ts` holds the shared behaviour (D10). Unit tests in `web/src/agent/openSession.test.ts`: `ignores_a_second_press_while_opening`, `says_not_opened_with_the_code`, `clears_the_problem_on_the_next_press`, `keeps_a_withdrawn_control_until_focus_leaves`. `web/e2e/harness.ts` gets the stand-in opener and `hostRef` (Interfaces, group 3), used by every spec file
- [x] 3.2 `web/src/pages/PageHeader.vue` and `web/src/app.css`: the control on the made-by line. Tests in `web/e2e/pages.spec.ts`: `header_opens_the_session`, `header_has_no_control_without_a_link`, `header_says_when_opening_fails`, `control_appears_when_the_session_reports`, `taken_over_page_keeps_focus_on_its_control`
- [x] 3.3 `web/src/list/PageRow.vue`, `ListHead.vue` (Actions spans 3), `HeldList.vue` (a held row keeps its owner as last seen), `web/src/preview/rowCard.ts` (`ACTION_CELLS` gains `.row-open`) and `app.css`: the 2 rem column before Pin with `data-role="open"`. Tests in `web/e2e/list.spec.ts`: `row_opens_the_session`, `rows_keep_columns_without_a_link`, `deleted_row_keeps_focus_on_its_open_button`, `taken_over_row_keeps_focus_on_its_open_button`; the existing `list_is_a_table_with_fixed_columns` now expects 9 cells a row, with the Actions heading over three of them
- [x] 3.4 `web/src/list/PageTile.vue` and `app.css`: the button in the footer, laid out as D2 says. Tests in `web/e2e/grid.spec.ts`: `card_opens_the_session`, `narrowest_card_footer_fits_three_buttons` (a 19 rem card: nothing overflows and no controls overlap), `taken_over_card_keeps_focus_on_its_open_button`, `taken_over_card_that_moves_keeps_a_clicks_focus`; the existing `card_grid_is_three_across_with_aligned_fields` passes
- [x] 3.5 Test in `web/e2e/a11y.spec.ts`: `open_in_claude_is_accessible` (axe finds nothing on a page, the list and the cards with the control shown, in light and dark; the control is reached by Tab before Pin and keeps focus after a press)

## 4. Docs

Review tier: T1.

- [x] 4.1 `docs/architecture/bindings/agent-host/README.md`: a new optional capability, Session Link (a reference the host gives a session, and a way to turn it into an address that brings the session up; without it the Owner UI offers no way to open a session). `claude-code.md` gets its row and term, including that the link form is undocumented. `docs/architecture/concepts.md`: the Owner Channel contract mentions opening a session if it lists what the owner can do
- [x] 4.2 `docs/architecture/bindings/platform/README.md` and `macos.md`: Browser Opener also opens a session's address in the app that handles it, and the code moved to `launcher.rs`. `storage.md`: the column and schema 10. `security.md`: the route, what it can open, and what a dishonest agent could do (D7). `flows.md`: a short Open a Session flow
- [x] 4.3 `DESIGN.md`: the made-by control, the Open column, the footer template, and what the `open` icon is for. `docs/guide.md`, The Page List and Page Controls: what the control does, that terminal sessions have none, what a clear means for it, and that a page from a `claude -p` run inside a session opens that session
- [x] 4.4 Test for the group: `sh scripts/docs/check-links.sh` and `pnpm --dir web design:lint` pass

## 5. Acceptance

- [ ] 5.1 Run and record in `design.md`:
  - `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
  - `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build`, then `cargo build`
  - `pnpm --dir web e2e`, `pnpm --dir web design:lint`
  - `sh scripts/docs/check-links.sh`
  - `openspec validate add-open-in-claude --strict`
- [ ] 5.2 Recheck the migration number against `origin/main`

After the merge, on the installed release (tracked in the roadmap, not here): press the control on a page, a row and a card, in the owner's browser and in the desktop app's Browser pane, and check that a terminal session's page has none.
