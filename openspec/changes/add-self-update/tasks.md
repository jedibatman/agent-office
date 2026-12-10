# Tasks: Add Self-Update

Work each code group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never GPG- or SSH-signed). See `design.md` for constants and decisions. Groups run in order; each ends with its own tests passing. Steps marked **(owner's yes)** change the machine: ask first, then read back. Tests never call the real `gh`, `codesign`, `launchctl` or `claude`. Unit tests use traits with fakes, as `Launchctl` does today; CLI and service tests use stand-in scripts named by `AGENT_OFFICE_TEST_GH`, `AGENT_OFFICE_TEST_CODESIGN` and `AGENT_OFFICE_TEST_LAUNCHCTL` under `AGENT_OFFICE_TEST_HOOKS=1` (design D4). Ignored tests run the real `codesign` by hand.

Branch review tier: T3 (downloads and runs new code, replaces the running service). Six reviewers.

## 0. Baseline

Review tier: T0.

- [ ] 0.1 Fetch and confirm the branch is on current `origin/main` with `add-release-builds` merged and archived; if `main` moved, merge it with one merge commit. Check no open PR or active change touches `service/mod.rs`, `browser_api.rs`, `notify.rs`, `launchd.rs`, `cli/mod.rs`, `host/`, `web/src/views/Settings.vue` or the migrations, and recheck that `0008` is still the next migration number
- [ ] 0.2 Run the Acceptance Commands; record failures that also fail on `origin/main` as pre-existing under a Baseline heading in `design.md`

## 1. Store

Review tier: T2 (schema change).

- [ ] 1.1 Write the failing tests in `crates/ao-core/src/updates.rs`: `update_setting_defaults_follow_build`, `set_update_mode_sends_event_once` (a repeat set sends nothing), `skipped_versions_round_trip`, and in the migration tests `migration_8_adds_update_tables`. Run `cargo test -p ao-core` and expect FAIL
- [ ] 1.2 Add `crates/ao-core/src/migrations/0008_updates.sql`, `crates/ao-core/src/updates.rs` and `Event::UpdateChanged` per D2. Verify `cargo test` passes
- [ ] 1.3 Commit "Store the update setting and state"

## 2. Check

Review tier: T2.

- [ ] 2.1 Write the failing tests in `crates/agent-office/src/update/choose.rs` and `check.rs`, with a fake `Gh` serving fixture JSON: `choose_stable_skips_prereleases`, `choose_prerelease_takes_highest`, `choose_offers_release_over_dev_build`, `choose_ignores_release_without_asset`, `choose_ignores_skipped_version`, `check_records_gh_missing`, `check_keeps_last_found_on_error`, `check_timer_stops_when_off` (paused tokio clock). Run `cargo test` and expect FAIL
- [ ] 2.2 Implement `update/choose.rs`, `update/check.rs` (the `Gh` trait and its real `gh api` runner) and the checker task in `service/mod.rs` per D3. Verify `cargo test` passes
- [ ] 2.3 Commit "Check GitHub releases for updates"

## 3. Verify, Preflight and Backup

Review tier: T3.

- [ ] 3.1 Write the failing tests in `crates/agent-office/src/update/install.rs`, with fake `Gh` and `Codesign` and fixture tarballs built in the test: `install_refuses_checksum_mismatch`, `install_refuses_path_outside_release_folder`, `install_refuses_unpinned_signature`, `install_refuses_wrong_reported_version`, `install_refuses_link_entries` (a symlink entry in the listing), `install_sets_aside_failed_preflight` (a fake new binary whose `service check` exits 1), `failed_verify_holds_until_next_check`, `install_retries_same_version_cleanly`, `backup_keeps_newest_three`. Each failure test also asserts `<home>/bin/agent-office` is byte-identical afterwards. Run `cargo test` and expect FAIL
- [ ] 3.2 Implement download, verify, preflight (`VACUUM INTO`, then `<new> service check`) and backup per D4 steps 1–4, holding `update.lock`. Add the ignored `real_codesign_rejects_adhoc_binary` test and run it once by hand. Verify `cargo test` passes
- [ ] 3.3 Commit "Verify and preflight an update before installing it"

## 4. Swap and Restart

Review tier: T3.

- [ ] 4.1 Write the failing tests: `plist_carries_install_path` and `service_flags_outdated_plist` in the launchd tests; in `update/install.rs`, `swap_replaces_binary_and_notifier` (temp home, fake launchctl; nothing is asserted about the plugin, which the old service must not write), `quiet_gate_rechecked_before_swap` (a run opens between preflight and the gate: nothing replaced, `run_open`, hold cleared), `second_installer_refuses_update_running`, `swap_failure_clears_hold_and_keeps_running`; in `crates/agent-office/tests/service.rs`, `agent_settings_route_refuses_mode`; in `crates/agent-office/tests/runner.rs`, `no_run_opens_after_gate` and `cleared_hold_lets_runs_start_again` (a run finishing during the hold is closed normally, and a waiting answer starts its run once the hold clears); in `crates/agent-office/tests/service.rs`, `restart_records_outcome_once` and `restart_records_not_applied_for_other_version`, and `start_rewrites_plugin_when_version_differs` (a home whose `claude-plugin/plugin/.claude-plugin/plugin.json` carries another version, a fake `claude` on `PATH`: after the service starts the new `VERSION` is in `plugin.json` and the fake was asked to refresh). Run `cargo test` and expect FAIL
- [ ] 4.2 Implement D7 (`PATH` in `render_plist`, the start-up comparison setting `plistOutdated`), the `hold_new_runs` flag in `service/runner.rs` (checked in `try_start`, clearing wakes the candidate loop; the gate counts runs under the runs map and slot locks), D4 steps 5–8 (gate under the hold, swap, `update-state.json`, exit 75 through the normal shutdown path, the post-restart record, pruning `updates/`), D5's gate as one function used by every caller, the start-up plugin check (a `host` function, met in `host/claude_code/plugin.rs`, tells whether `plugin.json`'s version differs from `VERSION`; if so `host::write_integration` then `host::refresh_integration`, warnings logged), and the agent routes `POST /update/check`, `/update/settings` and `/update/install` in `service/agent_api.rs`. Verify `cargo test` passes
- [ ] 4.3 Commit "Swap in a verified update and restart"

## 5. CLI

Review tier: T1.

- [ ] 5.1 Write the failing tests in `crates/agent-office/tests/cli.rs`, with the stand-in scripts and `AGENT_OFFICE_HOME` in a temp folder: with no service running, `update_check_prints_without_installing`, `update_to_refuses_older_version` (compared with the installed binary's version) and `update_cli_installs_and_reports_new_version` (the stand-in launchctl records the release's own `service install`); with a test service started the way `tests/service.rs` starts one, `update_refuses_while_run_open`, `update_cli_reports_service_verify_failure` (the stand-in codesign fails: the CLI prints `signature_mismatch` from the route) and `update_cli_delegates_to_running_service` (the route answers `restarting`, the service exits 75; nothing restarts it in the test, so with `AGENT_OFFICE_TEST_UPDATE_WAIT_MS=500` the CLI reports a timeout naming the version it waited for). Run `cargo test` and expect FAIL
- [ ] 5.2 Implement `agent-office update` per D9 in `cli/update.rs`. Verify `cargo test` passes
- [ ] 5.3 Commit "Add agent-office update"

## 6. Browser API

Review tier: T2 (new routes that start an install).

- [ ] 6.1 Write the failing tests in the browser API tests: `updates_get_reports_state`, `updates_settings_sets_mode_and_channel` (bad values refused 400), `updates_install_refuses_while_run_open` (409 `run_open`), `updates_install_refuses_update_running`, `updates_routes_need_paired_session` (401 without the cookie, 403 without the header), `update_changed_event_is_sent`; in `crates/agent-office/tests/service.rs`, with a paused clock, `auto_install_waits_for_open_run` and `auto_install_skips_dev_build`. Run `cargo test` and expect FAIL
- [ ] 6.2 Implement the four routes, the event and the automatic install loop per D5 and D6 in `service/browser_api.rs` and `service/mod.rs`. Verify `cargo test` passes
- [ ] 6.3 Commit "Add the update routes"

## 7. UI

Review tier: T2.

- [ ] 7.1 Write the failing tests: unit tests for the API client and types in `web/src/api.test.ts`; Playwright `web/e2e/updates.spec.ts` with the harness serving a fake update state: `settings_shows_available_update`, `settings_changes_update_mode` (a second tab sees it live), `update_notice_never_moves_focus`, `settings_shows_check_error`, `install_now_disables_buttons`. Run `pnpm --dir web test` and `pnpm --dir web e2e` and expect FAIL
- [ ] 7.2 Implement the Updates section in `web/src/views/Settings.vue` and the header notice per D6, using `DESIGN.md` components and tokens (record any new component in `DESIGN.md` and `theme.css` together). Add Settings › Updates to `web/e2e/a11y.spec.ts`. Verify the e2e steps pass
- [ ] 7.3 Commit "Show updates in Settings and the header"

## 8. Notifications

Review tier: T1.

- [ ] 8.1 Write the failing tests in `service/notify.rs` tests with the fake notifier: `update_notification_once_per_version`, `auto_install_notifies_after_restart`, `failed_preflight_notifies_in_auto_mode`, `update_notification_opens_settings`. Run `cargo test` and expect FAIL
- [ ] 8.2 Implement D8. Verify `cargo test` passes
- [ ] 8.3 Commit "Notify about updates"

## 9. Docs

Review tier: T0.

- [ ] 9.1 `README.md`: Updates (modes, channels, Check Now, `agent-office update`, what the guards check, no rollback, recovering a broken install by hand from a release). `docs/roadmap.md`: M6 status
- [ ] 9.2 Commit "Document updates"

## 10. After the Merge: Live Checks

Review tier: — (machine steps, shown on a checks page).

- [ ] 10.1 Wait for the merge's prerelease; **(owner's yes)** install it with the previous build's README steps (`service install` rewrites the plist with `PATH`); read back `service status` and the plist's `PATH`
- [ ] 10.2 Check Now in Settings: the check succeeds through `gh` from the LaunchAgent (the D3 assumption), and the channel shows Prerelease
- [ ] 10.3 **(owner's yes)** On the next prerelease, use Install Now; read back the version, the record backup, `last_install`, and that a notification still posts
- [ ] 10.4 The owner picks Install Automatically when ready; on the next merge, read back the automatic install, its notification and `last_install`

## Acceptance Commands

From the repo root:

```sh
pnpm --dir web install --frozen-lockfile && pnpm --dir web build
cargo build && cargo test
cargo clippy --all-targets -- -D warnings && cargo fmt --check
pnpm --dir web typecheck && pnpm --dir web test && pnpm --dir web e2e
sh scripts/release/test.sh
openspec validate --all --strict
```
