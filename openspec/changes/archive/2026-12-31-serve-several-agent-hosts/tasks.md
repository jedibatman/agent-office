# Tasks: Serve Several Agent Hosts at Once

Work each group test-first: write the failing tests, see them fail, implement, see them pass, then commit (never signed). Each test is named in a spec scenario or below. See `design.md` for the constraints and interfaces. Every group leaves the whole workspace building.

Branch review tier: **T3** (a schema migration, `launchd.rs` and `update/`). Six reviewers and one verifier, ending "Human approval required".

## 0. Baseline

Review tier: T0 (no code).

- [x] 0.1 Fetch; if `origin/main` has moved past `d402954a`, merge it with one merge commit. Check that migration 0012 is still free, and update Ordering and Overlap in `design.md`. Test: `openspec validate serve-several-agent-hosts --strict` passes
- [x] 0.2 Run the Acceptance commands on the untouched branch and record counts and any existing failure under Baseline in `design.md`. In `docs/roadmap.md`, mark the row in progress. Test: `sh scripts/docs/check-links.sh` passes

## 1. Core: Sessions Have a Host

Review tier: T3 (a migration).

- [x] 1.1 `crates/ao-core/src/migrations/0012_session_host.sql` and its entry in `crates/ao-core/src/db.rs`. Tests in `crates/ao-core/tests/db.rs`: new `migration_0012_adds_session_host_and_wake`; every `user_version` check there moves from 11 to 12, and the fresh-schema test also expects `host`, `woken_ms`, `interrupted` and `outer_session`
- [x] 1.2 `crates/ao-core/src/model.rs`: `HostId` with the form in Global Constraints. Test there: `host_id_accepts_only_its_form` (the values in the scenario `malformed_host_is_refused`, and `a`, `host`, `host-b2` and 32 characters accepted)
- [x] 1.3 `crates/ao-core/src/sessions.rs`: `record_signal` takes and always stores the host, and a changed host sends `SessionChanged`. `crates/ao-core/src/pages.rs`: `PublishInput.host`, stored under the folder's rule. Tests in `crates/ao-core/tests/sessions.rs`: `signal_sets_the_sessions_host`, `publish_keeps_a_signalled_host`, `malformed_host_is_refused`, `two_hosts_keep_their_own_pages_and_answers`; in `crates/ao-core/tests/pages.rs`: `publish_sets_host_with_the_folder`. `publish_does_not_move_hook_recorded_folder` passes with only its setup changed
- [x] 1.4 `crates/ao-core/src/sessions.rs` and `store.rs`: both rules take the host, `page_host` replaces `page_host_ref`, and `host_refs` partitions by host and reference; `model.rs`: `PageHost` and `QuietSession.host`. Tests in `crates/ao-core/tests/sessions.rs`: `label_rule_is_the_sessions_host`, `open_label_uses_the_sessions_host`, `unknown_host_session_keeps_its_pages_and_default_label`, `reference_moves_on_only_within_its_host`; `page_host_ref_reads_the_owning_session` also checks the host
- [x] 1.5 `crates/ao-core/src/runs.rs`: the host on `RunCandidate` and `OpenRun`. Test in `crates/ao-core/tests/runs.rs`: `run_candidates_and_open_runs_carry_the_host`
- [x] 1.6 `crates/agent-office/src/host/mod.rs`: `default_id`. `crates/agent-office/src/service/agent_api.rs`, `store_thread.rs` and `browser_api.rs`: the smallest edits that keep the workspace building, passing `host::default_id()` where a host is now needed. Tests: `default_id_is_the_migrations_default` in `crates/agent-office/tests/service.rs` (a row that names no host reads the same id), and `cargo test` passes
- [x] 1.7 `crates/ao-core/src/sessions.rs`: a signal that changes the host stores its own reference or none (D14). `docs/architecture/flows.md` and `storage.md` say so. Test in `crates/ao-core/tests/sessions.rs`: `host_change_clears_the_host_ref`

## 2. Socket: Requests Name Their Host

Review tier: T2 (a wire field).

- [x] 2.1 `crates/agent-office/src/service/agent_api.rs`: the optional `host` on `PublishRequest` and `SignalRequest`; missing or null is `host::default_id()`. Tests in `crates/agent-office/tests/service.rs`: `host_defaults_to_the_first_host_over_socket`, `malformed_host_is_422_over_socket`; `session_routes_over_socket` and `old_hook_route_and_fields_are_refused` pass unchanged
- [x] 2.2 `crates/agent-office/tests/service.rs`: the quiet sessions route carries each session's `host`, and its log line still holds a count only. Tests: `quiet_sessions_route_leaves_out_connected_waits` also reads `host`; `quiet_sessions_route_logs_a_count_only` passes unchanged

## 3. Service: The Session's Own Host

Review tier: T3 (3.2 edits `update/`, which `AGENTS.md` lists; also exported signatures and concurrency).

- [x] 3.1 `crates/agent-office/src/host/mod.rs`: `AgentHost::id`, `Hosts`; `host/claude_code/mod.rs`: the id `claude-code`. Tests in `host/mod.rs`: `hosts_are_found_by_id`, `two_hosts_with_one_id_are_refused`, `rules_follow_the_host`
- [x] 3.2 `crates/agent-office/src/service/mod.rs`, `store_thread.rs`, `cli/update.rs`, and the tests in `update/check.rs` and `update/install.rs` that build a host: `Arc<Hosts>` in place of one host, and `default_host` removed. Test: `cargo test -p agent-office` passes with no changed expectation
- [x] 3.3 `crates/agent-office/src/service/runner.rs`: `Shared` holds `Hosts`; `drive`, `outside_guards`, the command and `end_orphan_runs` use the candidate's or run's host; `HoldBack::NoHost`. Tests in `runner.rs`: `runner_asks_the_sessions_own_host`, `runner_holds_back_an_unknown_host`, `orphans_are_recognised_by_their_own_host`; in `crates/agent-office/tests/runner.rs`: `unknown_host_means_no_run`, which reads the service's log; `runner_obeys_host_verdicts` passes with its fake wrapped in `Hosts::of`
- [x] 3.4 `crates/agent-office/src/service/browser_api.rs`: `open_session` uses `page_host` and that host's link. Tests in `crates/agent-office/tests/browser_api.rs`: `api_open_session_unknown_host_is_409`; `api_open_session_launches_the_owners_link` and `api_owner_status_has_label_and_no_reference` pass unchanged

## 4. CLI and Installer: Host by Host

Review tier: T3 (`launchd.rs`, `update/start.rs`).

- [x] 4.1 `crates/agent-office/src/host/mod.rs` and `host/claude_code/`: `HostTools`, implemented for Claude Code by today's functions; `tools`, `find_tools`, `write_all`. Tests in `host/mod.rs`: `write_all_goes_on_after_a_failure`, `sweep_all_goes_on_after_a_failure`, `both_host_lists_name_the_same_hosts`
- [x] 4.2 `crates/agent-office/src/cli/quiet.rs`: the address and message come from the session's own host; with no such host the reason is `no_address`, as when it gives no address; the caller's own session is left out whichever host names it. The line building becomes a function that takes the tools. Tests: `quiet_session_line_uses_its_own_host` in `quiet.rs`; the `quiet_sessions_*` tests in `crates/agent-office/tests/cli.rs` pass unchanged
- [x] 4.3 `crates/agent-office/src/launchd.rs`: install writes, then refreshes, each host; uninstall sweeps each host's leftovers. The step list in `install`'s doc comment follows. Tests: `install_writes_plugin_at_binary_version` in `crates/agent-office/src/host/claude_code/plugin.rs` passes unchanged; in `crates/agent-office/tests/launchd.rs`, `install_warns_when_plugin_refresh_fails` passes unchanged, and new `install_goes_on_when_one_integration_fails` (the home holds a file that can't be replaced where the plugin folder goes: install succeeds with today's warning and `claude` isn't asked to refresh)
- [x] 4.4 `crates/agent-office/src/update/start.rs`: the refresh loops over `HostTools` with `needs_write`, taking the tools as an argument. Tests: `integrations_are_written_host_by_host` and `missing_integration_is_left_alone` in `start.rs`; `start_rewrites_plugin_when_version_differs` and `start_leaves_integration_alone_outside_home_bin` in `crates/agent-office/tests/service.rs` pass unchanged

## 5. Seam Test and Docs

Review tier: T1.

- [x] 5.1 `crates/agent-office/tests/seam.rs`: `no_host_terms_outside_the_binding` also fails on `codex`; the check on `host/mod.rs` covers every file directly in `src/host/` and also allows only `codex::`, `mod codex` and the type `Codex`. Tests: both existing tests pass, and `host_mod_names_the_binding_only_through_its_module` gains a refused line for each name
- [x] 5.2 `docs/architecture/storage.md`: the migration's row, "12 today", the four columns in the ER diagram and the table. `docs/architecture/README.md`: the `host/mod.rs` and Session lines, and the "one agent host" sentence under the design choices. `docs/architecture/runtime.md`: how a session's host is chosen. `docs/operations.md`: under No Downgrade, what this version's migration means for a failed update. Test: `sh scripts/docs/check-links.sh` passes
- [x] 5.3 `docs/architecture/bindings/agent-host/README.md`, rewritten as Contract Page in `design.md` says, and that several hosts can be served at once, each with an id. `docs/architecture/bindings/agent-host/claude-code.md`: the same order, a row for each new point, and the Boundary in Code column. `docs/architecture/concepts.md`: Office Service to Agent Host gains Wake; its Headless Resume entry no longer says a run is "bounded only by the host's standing permissions", but by the limit its binding states and enforces; and links to Attended Signal and Session Messaging still work. Test: `sh scripts/docs/check-links.sh` passes, and `grep -niE "claude|codex" docs/architecture/bindings/agent-host/README.md` finds only links to binding pages
- [x] 5.4 `docs/releases/<version>.md` for the release that will carry this change (the next stable version; [Releasing](../../../../docs/operations.md#releasing)). If another change has already started that file, add to it. Under Good to Know, say in plain words: this version changes the database, so if it doesn't start, Agent Office can't put the old version back by itself; you get one notice, and the fix is a newer release. Say that nothing else changes for Claude Code. Test: `sh scripts/docs/check-links.sh` passes, and the file isn't blank

## 6. Acceptance

- [x] 6.1 Run and record in `design.md`:
  - `cargo fmt --check`
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo test`
  - `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build`, then `cargo build`
  - `pnpm --dir web e2e`, on the installed Chromium build 1243 with no download, through an untracked Playwright config that sets only `executablePath`. Record which build ran, and compare with the three failures under Baseline
  - `git diff --exit-code origin/main -- plugin web/src macos` (nothing changed there)
  - `sh scripts/docs/check-links.sh`
  - `openspec validate serve-several-agent-hosts --strict`
- [x] 6.2 Try the upgrade on a copy, never the live home: copy a record backup of the owner's database (ask first) or a database made by the installed release into a scratch `AGENT_OFFICE_HOME`, run this build's `agent-office service check` and `service run` there on a spare port, and read a page and `GET /sessions/<id>`. Record the schema (12), the row counts before and after, and that the installed release then refuses the copy. Test: the counts match
- [x] 6.3 Right before the merge: `git fetch origin`, then `git ls-tree --name-only origin/main crates/ao-core/src/migrations/`. If `main` holds a 0012, merge it, renumber as Ordering and Overlap in `design.md` lists, and run 6.1 and 6.2 again. Test: the listing holds no number this branch also uses for another file. Checked 12/31/2026: `origin/main` is still at `0667ba98`, which this branch holds, and has no 0012. The top-level session repeats this check right before the merge. If it has to renumber, the specs are by then in `openspec/specs/`

When this change is archived, change the Purpose lines of `openspec/specs/session-tracking/spec.md` and `openspec/specs/unattended-reopen/spec.md` from "Claude Code session" to "session"; a change's spec files can't carry a Purpose.

After the merge, on the installed release (tracked in the roadmap, not here): one Claude Code session publishes, is answered while idle and wakes; Open in Claude works; the page list's labels look as before.
