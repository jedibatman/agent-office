# Tasks: Add Self-Update

Work each code group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never GPG- or SSH-signed). See `design.md` for constants and decisions. Groups run in order; each ends with its own tests passing. Steps marked **(owner's yes)** change the machine: ask first, then read back. Tests never call the real `gh`, `codesign`, `launchctl` or the agent host's program. Unit tests use traits with fakes, as `Launchctl` does today; out-of-process tests (`tests/service.rs`, `tests/browser_api.rs`, `tests/notify.rs`, `tests/cli.rs`, e2e) use the stand-ins `AGENT_OFFICE_TEST_GH` (the fake `gh`, design D3), `AGENT_OFFICE_TEST_CODESIGN` and `AGENT_OFFICE_TEST_LAUNCHCTL`, and the timings `AGENT_OFFICE_UPDATE_FIRST_CHECK_MS`, `_CHECK_MS` and `_RELOOK_MS`, all under `AGENT_OFFICE_TEST_HOOKS=1` in debug builds. A paused tokio clock only works in-process. Every test service is a dev build, so it never installs on its own. Ignored tests run the real `codesign` by hand. Nothing under either crate's `src/` outside `src/host/` may contain the text "claude" in any case (`crates/agent-office/tests/seam.rs`): the update code says "integration". Scenarios copied unchanged into the MODIFIED deltas keep their existing tests, which must still pass.

Branch review tier: T3 (downloads and runs new code, replaces the running service). Six reviewers.

## 0. Baseline

Review tier: T0.

- [ ] 0.1 Fetch and confirm the branch is on current `origin/main` with `add-release-builds` merged and archived; if `main` moved, merge it with one merge commit. Check no open PR or active change touches `service/mod.rs`, `browser_api.rs`, `agent_api.rs`, `notify.rs`, `runner.rs`, `launchd.rs`, `cli/`, `host/`, `macos/notifier/`, `web/src/views/Settings.vue`, `web/src/App.vue`, `web/src/live.ts` or the migrations, and recheck that `0009` is still the next migration number. Rechecked 12/11/2026: branch at main 042abe6, migration 0009 free (0008 is the last), no open PRs, and the only other active change is `switch-over-trial` (docs only). Recheck before merging.
- [ ] 0.2 Run the Acceptance Commands; record failures that also fail on `origin/main` as pre-existing under a Baseline heading in `design.md`

## 1. Store

Review tier: T2 (schema change).

- [ ] 1.1 Write the failing tests. In `crates/ao-core/tests/db.rs`: `migration_0009_adds_update_tables`; add `update_setting` and `update_state` to `open_creates_schema_v1`; change every `assert_eq!(user_version(&conn), 8)` to 9, in `open_creates_schema_v1`, `open_is_idempotent`, `migration_0002_adds_turn_columns`, `migration_0003_adds_deleted_pages`, `migration_0004_adds_unattended_setting`, `migration_0005_adds_list_fields`, `migration_0006_keeps_every_row_and_accepts_blocks`, `existing_backup_is_kept_and_startup_continues`, `new_database_gets_no_backup`, `racing_openers_apply_0006_once`, `migration_7_renames_config_dir_keeping_rows` and `migration_adds_replies_table` (the deltas to "Single Writer Store", "Table Rebuild Migrations", "Backup Before Schema 6" and "Replies Table Migration" say 9). In a new `crates/ao-core/tests/updates.rs`: `update_setting_defaults_follow_build`, `set_update_mode_sends_event_once` (a repeat set sends nothing), `skipped_versions_round_trip`, `update_changes_emit_events_after_commit` (one event per committed change, none on rollback), `last_person_answer_ms_ignores_agent_answers`, `vacuum_into_writes_a_consistent_copy`. Run `cargo test -p ao-core` and expect FAIL
- [ ] 1.2 Add `crates/ao-core/src/migrations/0009_updates.sql` (both tables, one row each, `installing_json` included) to the migration list in `db.rs`; add `crates/ao-core/src/updates.rs` (`Store` methods that take `prerelease_build: bool` where they resolve the channel, each real change emitting in its own write transaction; ending an install clears `installing` and writes `last_install` in one write), `Store::last_person_answer_ms()` (person-made answers only) and `Store::vacuum_into(path)` (on the store's own connection) per design D2, with `pub mod updates` in `lib.rs`; add the field-less `Event::UpdateChanged` to `events.rs` and fix any exhaustive match on `Event` in `crates/agent-office`. Verify `cargo test` passes
- [ ] 1.3 Commit "Store the update setting and state"

## 2. Check

Review tier: T2.

- [ ] 2.1 In `crates/agent-office/Cargo.toml`, move `semver` from `[dev-dependencies]` to `[dependencies]` (it stays in `[build-dependencies]`). Add the fake `gh`, `crates/agent-office/tests/fixtures/fake-gh.sh`, and the release lists `crates/agent-office/tests/fixtures/releases/available.json` (with `v0.1.1-pre.2` and its asset), `none.json` and `bad.json` (not JSON); the fake `launchctl`, `crates/agent-office/tests/fixtures/fake-launchctl.sh`; and `fake_release(dir, version, check_exit)` in `crates/agent-office/tests/common/mod.rs`, all as design D3 describes. The fake release is unsigned, so every test that installs it also sets the fake `codesign`
- [ ] 2.2 Write the failing tests: in `crates/agent-office/src/update/config.rs`, `update_overrides_need_test_hooks`; in `update/choose.rs`, `choose_stable_skips_prereleases`, `choose_prerelease_takes_highest`, `choose_offers_release_over_dev_build`, `choose_ignores_release_without_asset`, `choose_ignores_release_with_foreign_url`, `choose_ignores_skipped_version`; in `update/check.rs`, with a fake `Gh` serving fixture JSON, `check_records_gh_missing`, `check_keeps_last_found_on_error`, and `check_timer_stops_when_off` (in-process, paused tokio clock). Run `cargo test` and expect FAIL
- [ ] 2.3 Implement `update/mod.rs` (`pub mod update` in `lib.rs`; `prerelease_build()` from `version::VERSION` with `semver`), `update/config.rs` (`UpdateConfig::from_vars`, like `RunnerConfig::from_vars`; make `service::hooks_requested` `pub(crate)`), `update/choose.rs`, `update/check.rs` (the `Gh` trait and its real `gh api` runner, 30 s limit) and the checker task started from `service/mod.rs` per D3. Verify `cargo test` passes
- [ ] 2.4 Commit "Check GitHub releases for updates"

## 3. Verify, Preflight and Backup

Review tier: T3.

- [ ] 3.1 In `crates/agent-office/Cargo.toml`, move `sha2` from `[dev-dependencies]` to `[dependencies]`
- [ ] 3.2 Write the failing tests: in `crates/agent-office/src/update/error.rs`, `update_error_codes_map_to_status_and_exit` (every row of the D10 table); in `crates/agent-office/src/update/install.rs`, with fake `Gh` and `Codesign` and fixture tarballs built in the test, `install_refuses_checksum_mismatch`, `install_refuses_path_outside_release_folder`, `install_refuses_unpinned_signature`, `install_refuses_wrong_reported_version`, `install_refuses_link_entries` (a symlink entry in the listing), `install_sets_aside_failed_preflight` (a fake new binary whose `service check` exits 1), `failed_verify_holds_until_next_check`, `install_retries_same_version_cleanly`, `backup_keeps_newest_three`, `install_failure_clears_installing` (exactly two `UpdateChanged`: setting `installing`, then clearing it with `last_install` in one write), `second_installer_refuses_update_running`. Each failure test also asserts `<home>/bin/agent-office` is byte-identical afterwards. Run `cargo test` and expect FAIL
- [ ] 3.3 Implement `update/error.rs` (`UpdateError` per D10, its `{code, detail}` response and code-only logs) and D4 steps 1–4 in `update/install.rs`, holding `update.lock`, setting `installing` when it is taken, and an install guard whose `Drop` clears `installing` (with `last_install`, one write) and frees the lock on every stop (group 4 adds the run hold and the task). The database copies go through `Store::vacuum_into` on the store thread. Add the ignored `real_codesign_rejects_adhoc_binary` test and run it once by hand. Verify `cargo test` passes
- [ ] 3.4 Commit "Verify and preflight an update before installing it"

## 4. Swap and Restart

Review tier: T3.

- [ ] 4.1 Write the failing tests:
  - `crates/agent-office/tests/launchd.rs`: `plist_carries_install_path`, `service_flags_outdated_plist` (the pure comparison), and `plist_has_label_runatload_keepalive_throttle_and_logs` extended to `PATH`.
  - `crates/agent-office/src/update/install.rs`: `swap_replaces_binary_and_notifier` (temp home, fake launchctl; nothing is asserted about the integration, which the old service must not write), `quiet_gate_rechecked_before_swap` (a run opens between preflight and the gate: nothing replaced, `run_open`, hold cleared), `swap_failure_clears_hold_and_keeps_running` (the old binary is still in place), `install_cancelled_clears_hold_and_installing` (the waiting caller is dropped after the gate: the install runs on to its outcome; in a second run the install task is aborted during download: hold and `installing` cleared, `last_install` is `cancelled`, the lock free), `install_refusals_in_order`, `gate_sees_store_only_runs` (a real store with a run opened by `open_bare_run`, the runs map empty).
  - `crates/agent-office/src/update/auto.rs` (in-process, paused clock, fake installer): `auto_install_waits_for_open_run`, `auto_gate_waits_ten_quiet_minutes`, `auto_install_deferred_records_nothing`.
  - `crates/agent-office/tests/runner.rs`: `no_run_opens_after_gate`, `cleared_hold_lets_runs_start_again` (a run finishing during the hold is closed normally, and a waiting answer starts its run once the hold clears).
  - `crates/agent-office/src/host/claude_code/plugin.rs`: `installed_version_reads_plugin_json`.
  - `crates/agent-office/tests/service.rs`: `agent_settings_route_refuses_mode`, `update_check_route_answers_over_socket`, `installing_cleared_at_start`, `restart_records_outcome_once`, `restart_records_not_applied_for_other_version`, `swap_uses_launchctl_stand_in` (an install through the agent route with `fake_release` assets and the fake `codesign`: the fake `launchctl` log shows `lsregister -f`; a second home with the stand-in unset stops with `swap_failed` and an unchanged binary), `start_rewrites_plugin_when_version_differs` (copies the built binary into the temp home's `bin/` and starts that copy with a `plugin.json` of another version and `PATH` set to only a temp folder holding `tests/fixtures/fake-claude.sh` copied as `claude`, plus `/usr/bin:/bin`, so the real host program can't run: afterwards `plugin.json` carries `VERSION` and the fake was asked to refresh), `start_leaves_integration_alone_outside_home_bin` (the same home and `PATH`, started from `target/`: `plugin.json` unchanged, the fake never ran).
  - `crates/agent-office/tests/browser_api.rs`: `api_updates_reports_state` (`GET /api/updates` lands in this group, so `installing_cleared_at_start` and the restart tests can read through it).

  Run `cargo test` and expect FAIL
- [ ] 4.2 Implement:
  - D7 in `launchd.rs`: `render_plist(home, logs, path)`, install passing its `PATH`, and the pure comparison that sets `plist_outdated` at start for the installed binary.
  - `hold_new_runs` in `service/runner.rs` (checked in `try_start` beside `shutting_down`, cleared to wake the candidate loop; the gate counts runs under the runs map and slot locks).
  - D4 steps 5–7 in `update/install.rs` (gate from `Store::open_runs()` and the runs map, shared with the early refusals in their order; notifier swapped before the binary; the fake `launchctl` under test hooks, never the real tools), each install in its own spawned task that callers wait on through a `oneshot`, with the install guard also clearing `hold_new_runs`; and `service::run` returning `Result<Stopped, Error>` (`Signal` or `UpdateRestart`) instead of `Result<(), Error>`, with `run_foreground` in `cli/service.rs` exiting 75 for `UpdateRestart`.
  - D4 step 8 in `update/start.rs`, called from `service/mod.rs` in the order design D4 gives: clear `installing` and record the `update-state.json` outcome on the store thread before serving; prune `updates/`; after the notifier, the plist comparison, the integration check in the background (only when the canonicalised running executable is `<home>/bin/agent-office` and the installed integration's version differs), the checker and the automatic loop.
  - `host::integration_version(home) -> Option<String>` in `host/mod.rs`, calling `claude_code::plugin::installed_version` in `host/claude_code/plugin.rs`.
  - D5's gate as one function and the automatic loop in `update/auto.rs` (person-made answers only; a deferral records nothing).
  - `GET /api/updates` in `service/browser_api.rs` (snake_case fields per D6).
  - The agent routes `POST /updates/check`, `/updates/settings` (only `channel`; unknown fields 422) and `/updates/install` in `service/agent_api.rs`.

  Verify `cargo test` passes, `tests/seam.rs` included
- [ ] 4.3 Commit "Swap in a verified update and restart"

## 5. CLI

Review tier: T3 (starts installs and runs a downloaded release's install).

- [ ] 5.1 Write the failing tests in `crates/agent-office/tests/cli.rs`, with the stand-ins, `fake_release` assets and `AGENT_OFFICE_HOME` in a temp folder: with no service running, `update_check_prints_without_installing`, `update_to_refuses_older_version` (compared with the installed binary's version; exit 3 `nothing_to_install`) and `update_cli_installs_and_reports_new_version` (the fake release binary records its own `service install`; a record backup exists); with a test service started the way `tests/service.rs` starts one, `update_refuses_while_run_open` (opened with the `/test-hooks/open-run` hook; exit 3 `run_open`), `update_cli_reports_service_verify_failure` (the stand-in codesign fails: the CLI prints `signature_mismatch` from the route and exits 3) and `update_cli_delegates_to_running_service` (the route answers `restarting`, the service exits 75; nothing restarts it in the test, so with `AGENT_OFFICE_TEST_UPDATE_WAIT_MS=500` the CLI exits 4 with `restart_timeout` naming the version it waited for). Run `cargo test` and expect FAIL
- [ ] 5.2 Implement `agent-office update` per D9 in a new `cli/update.rs`, added to `AgentCommand` and the module list in `cli/mod.rs`; with the service stopped it holds `<home>/service.lock` while it runs D4 steps 1–4. Verify `cargo test` passes
- [ ] 5.3 Commit "Add agent-office update"

## 6. Browser API

Review tier: T2 (new routes that start an install).

- [ ] 6.1 Write the failing tests in `crates/agent-office/tests/browser_api.rs`, against a test service with the fake `gh`: `api_updates_settings_sets_mode_and_channel` (bad values and unknown fields 422 `invalid_data`), `api_updates_install_refuses_while_run_open` (409 `run_open`), `api_updates_install_refuses_update_running` (the test holds `<home>/update.lock`; 409), `api_updates_install_refuses_nothing_to_install` (409), `api_updates_routes_need_paired_session` (401 without the cookie, 403 without the header), `api_update_changed_event_is_sent`. Run `cargo test` and expect FAIL
- [ ] 6.2 Implement the three POST routes per D6 in `service/browser_api.rs` (snake_case fields, errors through `UpdateError`). Verify `cargo test` passes
- [ ] 6.3 Commit "Add the update routes"

## 7. UI

Review tier: T2.

- [ ] 7.1 Write the failing tests:
  - `web/src/live.test.ts`: `use_updates_reloads_on_update_changed`.
  - `web/e2e/harness.ts`: export `FAKE_GH` and `updateEnv(fixture, more?)`, which returns `{AGENT_OFFICE_TEST_GH: FAKE_GH, AO_FAKE_GH_RELEASES: <repo>/crates/agent-office/tests/fixtures/releases/<fixture>.json, AGENT_OFFICE_UPDATE_FIRST_CHECK_MS: '50', ...more}`. A spec chooses its fixture when it starts its service: `startService({ hooks: true, env: () => updateEnv('available') })`. One fixture per service; a spec that needs another starts another service. A spec that must control when the check runs passes a long `AGENT_OFFICE_UPDATE_FIRST_CHECK_MS` in `more` and triggers the check itself with `POST /updates/check` on the socket.
  - `web/e2e/updates.spec.ts`: `settings_shows_available_update` (`available`), `settings_changes_update_mode` (a second tab sees it live), `update_notice_never_moves_focus` (long first check, focus in a page's message box, then the socket check), `settings_shows_check_error` (`bad`, Check Now), `install_now_disables_buttons` (`available` with `AO_FAKE_GH_DOWNLOAD_SLEEP: '3'` and no assets: disabled while installing, enabled again after `download_failed`), `settings_updates_route_shows_updates`.
  - `web/e2e/a11y.spec.ts`: add Settings with its Updates section showing an available update, and the header notice, to `a11y_no_serious_violations_light_and_dark` (light and dark).

  Run `pnpm --dir web test` and `pnpm --dir web e2e` and expect FAIL
- [ ] 7.2 Implement per D6: the `Updates` type and `update_changed` in `web/src/types.ts`; `useUpdates()` in `web/src/live.ts`; the three calls in `web/src/api.ts`; `/settings/updates` in `web/src/router.ts`; the Updates section in `web/src/views/Settings.vue`; the header notice inline in `web/src/App.vue`. Use `DESIGN.md` components and tokens; record any new component in `DESIGN.md` and `web/src/theme.css` together. Verify the web tests and e2e pass
- [ ] 7.3 Commit "Show updates in Settings and the header"

## 8. Notifications

Review tier: T1.

- [ ] 8.1 Write the failing tests:
  - `crates/agent-office/tests/notify.rs`, with the recording fake helper and the fake `gh`: `update_notification_once_per_version`, `update_notification_passed_as_arguments`, `auto_install_notifies_after_restart` (the home is seeded with `update-state.json` naming the running version with `auto: true`).
  - `crates/agent-office/src/update/notice.rs`, with a fake `Notifier`: `failed_preflight_notifies_in_auto_mode` (in-process, since a test service is a dev build and never installs on its own).
  - `crates/agent-office/tests/service.rs`: `auto_install_skips_dev_build` (mode `auto` set in the database before start, short first check and re-look: the fake `gh` log shows no `release download`, and the fake helper got one `post-update`).
  - `crates/agent-office/tests/notifier_bundle.rs`: `notifier_handles_post_update_verb` (`macos/notifier/main.swift` accepts `post-update <title> <body>` and runs `open --updates` for its click).
  - `crates/agent-office/tests/cli.rs`: `open_updates_print_prints_settings_url`, `open_updates_with_page_id_exits_2`.

  Run `cargo test` and expect FAIL
- [ ] 8.2 Implement D8: the `post-update` verb and its click in `macos/notifier/main.swift` (usage line and header comment too); `Notifier::post_update` with `AppNotifier` and `NoNotifier` in `service/notify.rs`; `update/notice.rs`; `--updates` in `cli/open.rs` (it can't be given with a page id); the header comment of `tests/fixtures/fake-notifier.sh` naming both verbs. Build the helper with `macos/notifier/build.sh` as `docs/development.md` describes. Verify `cargo test` passes
- [ ] 8.3 Commit "Notify about updates"

## 9. Docs

Review tier: T0.

- [ ] 9.1 Per AGENTS.md, Keeping Docs Current:
  - `docs/operations.md`: the summary line at the top; Upgrade rewritten around self-update (modes, channels, Check Now, Install Now, `agent-office update` and its exit codes, what the guards check, no rollback); Back Up gains the record backups in `<home>/backups/`; Files and Logs gains `update.lock`, `updates/`, `backups/` and `update-state.json`; Troubleshooting gains `gh_missing` and `gh_failed`, an outdated plist ("run `agent-office service install`"), and recovering a crash-looping build by hand from a release.
  - `docs/guide.md`: Settings › Updates, the header notice, and update notifications (under Notifications).
  - `docs/development.md`: the update test hooks and stand-ins (the fake `gh` and its fixtures, the fake `launchctl`, `fake_release`, `updateEnv`), and `web/e2e/updates.spec.ts`.
  - `docs/architecture/runtime.md`: the new files, the start-up steps, the checker and automatic-install timers, exit 75 and the KeepAlive restart.
  - `docs/architecture/storage.md`: the two tables and schema 9; rewrite the concurrent-branch paragraph that names `add-self-update`'s planned number.
  - `docs/architecture/flows.md`: the update flow under Install and Upgrade.
  - `docs/architecture/security.md`: the token never read, the pinned signature check, the tarball rules, and the new test hooks.
  - `docs/architecture/concepts.md` and `docs/architecture/bindings/platform/README.md`: the Office Service to Platform contract gains release fetch, signature check and supervised restart; if the Office Service to Platform edge label changes, change it in both `concepts.md` and `docs/architecture/README.md` so the context diagrams stay the same.
  - `docs/architecture/bindings/platform/macos.md`: `codesign`, the KeepAlive restart on exit 75, `PATH` in the plist, and the update click target.
  - `docs/architecture/bindings/agent-host/README.md`: the integration is brought to the binary's version at start; `claude-code.md`: the `plugin.json` version check behind `host::integration_version`.
  - `docs/architecture/README.md`: the Known Gaps entry naming `add-self-update` (the schema count) updated to past tense, and the Non-Goals line that calls self-update planned work.
  - `DESIGN.md` and `web/src/theme.css` only if group 7 added a component; `README.md` only if its pointer changes.
  - `docs/roadmap.md`: the M6 row and the summary.

  Run `sh scripts/docs/check-links.sh`
- [ ] 9.2 Commit "Document updates"

## 10. After the Merge: Live Checks

Review tier: — (machine steps, shown on a checks page).

- [ ] 10.1 Wait for the merge's prerelease; **(owner's yes)** install it with the steps in `docs/operations.md` (Upgrade, as the previous build documents it; `service install` rewrites the plist with `PATH`); read back `service status` and the plist's `PATH`
- [ ] 10.2 Check Now in Settings: the check succeeds through `gh` from the LaunchAgent (the D3 assumption), and the channel shows Prerelease
- [ ] 10.3 **(owner's yes)** On the next prerelease, click its "Update available" notification (Settings opens at Updates), then use Install Now; read back the version, the record backup, `last_install`, and that a page notification still posts
- [ ] 10.4 The owner picks Install Automatically when ready; on the next merge, read back the automatic install, its notification and `last_install`

## Acceptance Commands

From the repo root:

```sh
pnpm --dir web install --frozen-lockfile && pnpm --dir web build
cargo build && cargo test
cargo clippy --all-targets -- -D warnings && cargo fmt --check
pnpm --dir web typecheck && pnpm --dir web test && pnpm --dir web e2e
sh scripts/release/test.sh
sh scripts/docs/check-links.sh
openspec validate --all --strict
```

## Archive

When the change is archived: move its roadmap row to Done (linking the archive folder) and update the roadmap summary, add its D-numbered decisions (D1–D10) to `docs/decisions/README.md`, and run `sh scripts/docs/check-links.sh` (AGENTS.md, Keeping Docs Current).
