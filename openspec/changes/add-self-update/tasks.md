# Tasks: Add Self-Update

Work each code group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never GPG- or SSH-signed). See `design.md` for constants and decisions. Groups run in order; each ends with its own tests passing. Steps marked **(owner's yes)** change the machine: ask first, then read back. Tests never reach the network or call the real `codesign`, `launchctl`, `osascript` or the agent host's program. Unit tests use traits with fakes (`Http`, `Codesign`, `Launchctl`); out-of-process tests (`tests/service.rs`, `tests/browser_api.rs`, `tests/notify.rs`, `tests/cli.rs`) use a local feed server through `AGENT_OFFICE_TEST_FEED_URL` with manifests signed by the committed test key (`AGENT_OFFICE_TEST_UPDATE_PUBKEY`, design D3), the stand-ins `AGENT_OFFICE_TEST_CODESIGN`, `AGENT_OFFICE_TEST_LAUNCHCTL` and `AGENT_OFFICE_OSASCRIPT` (the existing `tests/fixtures/fake-osascript.sh`, for the confirm dialog), and the timings `AGENT_OFFICE_UPDATE_FIRST_CHECK_MS`, `_CHECK_MS` and `_RELOOK_MS`, all under `AGENT_OFFICE_TEST_HOOKS=1` in debug builds. A paused tokio clock only works in-process. Every test service is a dev build, so it never installs on its own. Ignored tests run the real `codesign` by hand. Nothing under either crate's `src/` outside `src/host/` may contain the text "claude" in any case (`crates/agent-office/tests/seam.rs`): the update code says "integration". Scenarios copied unchanged into the MODIFIED deltas keep their existing tests, which must still pass. Replan (12/11/2026, design D1): no screen shows updates in this change, so no group touches `web/`; the browser routes stay as the menu bar app's API.

Branch review tier: T3 (downloads and runs new code, trusts a signed feed, replaces the running service, signs in CI). Six reviewers.

## 0. Baseline

Review tier: T0.

- [x] 0.1 Fetch and confirm the branch is on current `origin/main` with `add-release-builds` merged and archived, and that "Open-source agent-office: clean public repo" has published the public repo (its slug becomes `AGENT_OFFICE_REPO`); if `main` moved, merge it with one merge commit. Check no open PR or active change touches `service/mod.rs`, `browser_api.rs`, `agent_api.rs`, `notify.rs`, `runner.rs`, `launchd.rs`, `cli/`, `host/`, `macos/notifier/`, `web/src/views/Settings.vue`, `web/src/App.vue`, `web/src/live.ts`, `scripts/release/`, `.github/workflows/release.yml`, `macos/signing/` or the migrations, and recheck that `0009` is still the next migration number. Rechecked 12/11/2026: branch at main 042abe6, migration 0009 free (0008 is the last), no open PRs, and the only other active change is `switch-over-trial` (docs only). Recheck before merging.
- [x] 0.2 Run the Acceptance Commands; record failures that also fail on `origin/main` as pre-existing under a Baseline heading in `design.md`
- [ ] 0.3 **(owner's yes)** On the owner's Mac, generate the update signing key pair with `minisign -G` (installing `minisign` from Homebrew first if missing, as part of the same yes), with a password. The pair must be Ed25519 (classic minisign): if the installed `minisign` defaults to another algorithm, pass the flag that selects Ed25519, and confirm by reading the public key's algorithm (its first two base64-decoded bytes are `Ed`). The owner stores the secret key and its password as the public repo's Actions secrets `UPDATE_SIGNING_KEY` and `UPDATE_SIGNING_KEY_PASSWORD` and keeps an offline backup where the owner chooses; the secret never goes on a page, in chat or in the repo. Commit only the public key as `macos/signing/update-keys.pub`. If the owner says yes to Q7 on the plan page (recommended), the update and code-signing secrets go in a GitHub environment `release` whose deployment rules allow only `main` and `v*` tags, instead of repo secrets, and a tag ruleset limits who can push `v*` tags. The code-signing `.p12` and its password live only in the owner's 1Password (Private vault, items "Agent Office Code Signing (.p12)" and "Agent Office Code Signing (.p12 password)", made 12/11/2026 by the clean-public-repo change with a new certificate): move them into the `release` environment by piping `op` output straight into `gh secret set --env release` (the `.p12` base64-encoded), never through a file, chat or page, then remove the repo-level copies of `MACOS_CODESIGN_P12_BASE64` and `MACOS_CODESIGN_P12_PASSWORD`, and add `environment: release` to the `release` job in `release.yml`. Read back: the secret names exist where intended (`gh secret list`, names only, per environment), the environment's deployment rules and the ruleset, and that the committed file holds one Ed25519 key

## 1. Store

Review tier: T2 (schema change).

- [x] 1.1 Write the failing tests. In `crates/ao-core/tests/db.rs`: `migration_0009_adds_update_tables`; add `update_setting` and `update_state` to `open_creates_schema_v1`; change every `assert_eq!(user_version(&conn), 8)` to 9, in `open_creates_schema_v1`, `open_is_idempotent`, `migration_0002_adds_turn_columns`, `migration_0003_adds_deleted_pages`, `migration_0004_adds_unattended_setting`, `migration_0005_adds_list_fields`, `migration_0006_keeps_every_row_and_accepts_blocks`, `existing_backup_is_kept_and_startup_continues`, `new_database_gets_no_backup`, `racing_openers_apply_0006_once`, `migration_7_renames_config_dir_keeping_rows` and `migration_adds_replies_table` (the deltas to "Single Writer Store", "Table Rebuild Migrations", "Backup Before Schema 6" and "Replies Table Migration" say 9). In a new `crates/ao-core/tests/updates.rs`: `update_setting_defaults_follow_build`, `set_update_mode_sends_event_once` (a repeat set sends nothing), `skipped_versions_round_trip`, `update_changes_emit_events_after_commit` (one event per committed change, none on rollback), `last_person_answer_ms_ignores_agent_answers`, `vacuum_into_writes_a_consistent_copy`. Run `cargo test -p ao-core` and expect FAIL
- [x] 1.2 Add `crates/ao-core/src/migrations/0009_updates.sql` (both tables, one row each, `installing_json` included) to the migration list in `db.rs`; add `crates/ao-core/src/updates.rs` (`Store` methods that take `prerelease_build: bool` where they resolve the channel, each real change emitting in its own write transaction; ending an install clears `installing` and writes `last_install` in one write), `Store::last_person_answer_ms()` (person-made answers only) and `Store::vacuum_into(path)` (on the store's own connection) per design D2, with `pub mod updates` in `lib.rs`; add the field-less `Event::UpdateChanged` to `events.rs` and fix any exhaustive match on `Event` in `crates/agent-office`. Verify `cargo test` passes
- [x] 1.3 Commit "Store the update setting and state"

## 2. Check

Review tier: T3 (decides which code the app trusts).

- [x] 2.1 In `crates/agent-office/Cargo.toml`: move `semver` from `[dev-dependencies]` to `[dependencies]` (it stays in `[build-dependencies]`); add `reqwest = { version = "0.13", default-features = false, features = ["rustls", "system-proxy"] }` and `minisign-verify = "0.3"`; add the `minisign` crate to `[dev-dependencies]`. Confirm with reqwest's docs for the pinned version (0.13.5 or later) that `rustls` uses `rustls-platform-verifier`, that environment proxies apply with these features, and that `system-proxy` reads macOS's manual proxy settings when they're unset, and record the dependency cost per design D3 (new crates in `Cargo.lock`, a clean release build's time, the release binary's size, before and after) in a Dependency Cost note in `design.md`. Add the test key pair `crates/agent-office/tests/fixtures/feed/test-key.pub` and the unencrypted `test-key.key` (comment line: a test key release builds never trust); `feed_server` and `fake_release(feed, version, check_exit)` in `crates/agent-office/tests/common/mod.rs`; `crates/agent-office/tests/fixtures/fake-codesign.sh` and `fake-launchctl.sh`; and the e2e fixtures `available`, `none`, `bad` and `bad-signature` under `crates/agent-office/tests/fixtures/feed/`, written by the ignored `regenerate_feed_fixtures` in a new `crates/agent-office/tests/feed_fixtures.rs`, all as design D3 describes. The fake release is unsigned, so every test that installs it also sets the fake `codesign`
- [x] 2.2 Write the failing tests:
  - `crates/agent-office/src/update/config.rs`: `update_overrides_need_test_hooks`.
  - `crates/agent-office/src/update/manifest.rs`: `embedded_keys_accept_either_key`, `release_keys_exclude_test_key`, `test_key_needs_test_hooks`, `manifest_rejects_channel_mismatch`, `manifest_stable_refuses_prerelease_version`, `manifest_rejects_foreign_url`, `manifest_rejects_mismatched_tag_or_asset`, `manifest_offers_release_over_dev_build`, `manifest_not_available_at_or_below_running`, `manifest_ignores_skipped_version`.
  - `crates/agent-office/src/update/check.rs`, with a fake `Http`: `check_records_fetch_failed`, `check_verifies_before_parsing`, `check_keeps_last_found_on_error`, `check_treats_missing_manifest_as_no_release`, and `check_timer_stops_when_off` (in-process, paused tokio clock).
  - `crates/agent-office/tests/update_http.rs`, the real client against `feed_server`: `http_client_refuses_plain_http` (test hooks off: an error and no request logged), `http_get_stops_past_cap`, `http_download_stops_past_cap_and_removes_file`, `http_times_out` (the fetch limit shortened under test hooks).
  - `crates/agent-office/src/update/check.rs`, also: `test_hooks_without_feed_make_no_request`.
  - `crates/agent-office/tests/feed_fixtures.rs`: `feed_fixtures_verify_with_test_key`.

  Run `cargo test` and expect FAIL
- [x] 2.3 Implement `update/mod.rs` (`pub mod update` in `lib.rs`; `prerelease_build()` from `version::VERSION` with `semver`), `update/config.rs` (`UpdateConfig::from_vars`, like `RunnerConfig::from_vars`; make `service::hooks_requested` `pub(crate)`), `update/http.rs` (`pub`; the `Http` trait and its `reqwest` client: HTTPS only, at most 5 redirects, byte caps and time limits, the partial file removed on failure, errors stored without their URL; under test hooks plain HTTP and `.no_proxy()` for the test feed, no request at all without it, and the shortened limits), `AGENT_OFFICE_REPO` in `build.rs` if it isn't there yet (from the environment, defaulting to the public repo's slug), `update/manifest.rs` (the built-in keys from `macos/signing/update-keys.pub`, the test key only under test hooks, verify before parse, the manifest rules), `update/check.rs` (the two fetches, 404 as no release, errors into `last_error`) and the checker task started from `service/mod.rs`, per D3. Verify `cargo test` passes
- [x] 2.4 Commit "Check the signed update feed"

## 3. Verify, Preflight and Backup

Review tier: T3.

- [x] 3.1 In `crates/agent-office/Cargo.toml`, move `sha2` from `[dev-dependencies]` to `[dependencies]`
- [x] 3.2 Write the failing tests: in `crates/agent-office/src/update/error.rs`, `update_error_codes_map_to_status_and_exit` (every row of the D10 table); in `crates/agent-office/src/update/install.rs`, with fake `Http` and `Codesign` and fixture tarballs and signed manifests built in the test, `install_refuses_checksum_mismatch` (against the manifest's `sha256`), `download_stops_past_manifest_size`, `install_refuses_path_outside_release_folder`, `install_refuses_unpinned_signature`, `install_refuses_wrong_reported_version`, `install_refuses_link_entries` (a symlink entry in the listing), `install_sets_aside_failed_preflight` (a fake new binary whose `service check` exits 1), `failed_verify_holds_until_next_check`, `install_retries_same_version_cleanly`, `backup_keeps_newest_three`, `install_failure_clears_installing` (exactly three `UpdateChanged`: the install's check, setting `installing` once the early refusals pass, then clearing it with `last_install` in one write), `install_checks_extracted_tree`, `test_hooks_without_codesign_never_run_it`, `install_compares_with_installed_binary`, `second_installer_refuses_update_running`. Each failure test also asserts `<home>/bin/agent-office` is byte-identical afterwards. Run `cargo test` and expect FAIL
- [x] 3.3 Implement `update/error.rs` (`UpdateError` per D10, its `{code, detail}` response and code-only logs) and D4 steps 1–4 in `update/install.rs` (the install's own check first, then the download through `Http` capped at the manifest's `size`), holding `update.lock`, setting `installing` only once the early refusals pass, walking the extracted tree with `symlink_metadata`, comparing with the installed binary's version outside test hooks, and an install guard whose `Drop` clears `installing` (with `last_install`, one write) and frees the lock on every stop (group 4 adds the run hold and the task). The database copies go through `Store::vacuum_into` on the store thread. Add the ignored `real_codesign_rejects_adhoc_binary` test and run it once by hand. Verify `cargo test` passes
- [x] 3.4 Commit "Verify and preflight an update before installing it"

## 4. Swap and Restart

Review tier: T3.

- [x] 4.1 Write the failing tests:
  - `crates/agent-office/tests/launchd.rs`: `plist_carries_install_path`, `service_flags_outdated_plist` (the pure comparison), and `plist_has_label_runatload_keepalive_throttle_and_logs` extended to `PATH`.
  - `crates/agent-office/src/update/install.rs`: `swap_replaces_binary_and_notifier` (temp home, fake launchctl; nothing is asserted about the integration, which the old service must not write), `quiet_gate_rechecked_before_swap` (a run opens between preflight and the gate: nothing replaced, `run_open`, hold cleared), `swap_failure_clears_hold_and_keeps_running` (the binary write fails: the old binary is still in place and `update-state.json` is gone), `install_cancelled_clears_hold_and_installing` (the waiting caller is dropped after the gate: the install runs on to its outcome; in a second run the install task is aborted during download: hold and `installing` cleared, `last_install` is `cancelled`, the lock free), `install_refusals_in_order` (with a manifest signed by an unknown key for the third refusal), `gate_sees_store_only_runs` (a real store with a run opened by `open_bare_run`, the runs map empty).
  - `crates/agent-office/src/update/auto.rs` (in-process): `auto_install_waits_for_open_run` and `auto_gate_waits_ten_quiet_minutes` (paused clock, fake loop target), `auto_install_deferred_records_nothing` (a real store, installer and clock, with a short re-look).
  - `crates/agent-office/tests/runner.rs`: `no_run_opens_after_gate`, `cleared_hold_lets_runs_start_again` (the hold driven through the debug-only `/test-hooks/hold-runs`: a run finishing during the hold is closed normally, and a waiting answer starts its run once the hold clears).
  - `crates/agent-office/src/host/claude_code/plugin.rs`: `installed_version_reads_plugin_json`.
  - `crates/agent-office/tests/service.rs`: `agent_settings_route_refuses_mode`, `update_check_route_answers_over_socket`, `installing_cleared_at_start`, `restart_records_outcome_once`, `restart_records_not_applied_for_other_version`, `restart_ignores_garbled_state_file`, `swap_uses_launchctl_stand_in` (an install through the agent route with `fake_release` assets and the fake `codesign`: the fake `launchctl` log shows `lsregister -f`; a second home with the stand-in unset stops with `swap_failed` and an unchanged binary), `start_rewrites_plugin_when_version_differs` (copies the built binary into the temp home's `bin/` and starts that copy with a `plugin.json` of another version and `PATH` set to only a temp folder holding `tests/fixtures/fake-claude.sh` copied as `claude`, plus `/usr/bin:/bin`, so the real host program can't run: afterwards `plugin.json` carries `VERSION` and the fake was asked to refresh), `start_leaves_integration_alone_outside_home_bin` (the same home and `PATH`, started from `target/`: `plugin.json` unchanged, the fake never ran).
  - `crates/agent-office/tests/browser_api.rs`: `api_updates_reports_state` (`GET /api/updates` lands in this group, so `installing_cleared_at_start` and the restart tests can read through it).

  Run `cargo test` and expect FAIL
- [x] 4.2 Implement:
  - D7 in `launchd.rs`: `render_plist(home, logs, path)`, install passing its `PATH`, and the pure comparison that sets `plist_outdated` at start for the installed binary.
  - `hold_new_runs` in `service/runner.rs` (checked in `try_start` beside `shutting_down`, cleared to wake the candidate loop; the gate counts runs under the runs map and slot locks).
  - D4 steps 5–7 in `update/install.rs` (gate from `Store::open_runs()` and the runs map, shared with the early refusals in their order; notifier swapped first, then `update-state.json` written, then the binary written last with `paths::write_atomic` (mode 0755), removing `update-state.json` if that fails; the fake `launchctl` under test hooks, never the real tools), each install in its own spawned task that callers wait on through a `oneshot`, with the install guard also clearing `hold_new_runs`; and `service::run` returning `Result<Stopped, Error>` (`Signal` or `UpdateRestart`) instead of `Result<(), Error>`, with `run_foreground` in `cli/service.rs` exiting 75 for `UpdateRestart`.
  - D4 step 8 in `update/start.rs`, called from `service/mod.rs` in the order design D4 gives: clear `installing` and record the `update-state.json` outcome on the store thread before serving; prune `updates/`; after the notifier, the plist comparison, the integration check in the background (only when the canonicalised running executable is `<home>/bin/agent-office` and the installed integration's version differs), the checker and the automatic loop.
  - `host::integration_version(home) -> Option<String>` in `host/mod.rs`, calling `claude_code::plugin::installed_version` in `host/claude_code/plugin.rs`.
  - D5's gate as one function and the automatic loop in `update/auto.rs`, which checks the gate from stored state before calling the installer (person-made answers only; a deferral takes no lock, makes no request and sends no event).
  - `GET /api/updates` in `service/browser_api.rs` (snake_case fields per D6).
  - The agent routes `POST /updates/check`, `/updates/settings` (only `channel`; unknown fields 422) and `/updates/install` in `service/agent_api.rs`.

  Verify `cargo test` passes, `tests/seam.rs` included
- [x] 4.3 Commit "Swap in a verified update and restart"

## 5. CLI

Review tier: T3 (starts installs and runs a downloaded release's install).

- [x] 5.1 Write the failing tests in `crates/agent-office/tests/cli.rs`, with the feed server, the test key, the stand-ins, `fake_release` and `AGENT_OFFICE_HOME` in a temp folder: with no service running, `update_check_prints_without_installing`, `update_channel_sets_channel_first`, `update_to_refuses_older_version` (compared with the installed binary's version; exit 3 `nothing_to_install`) and `update_cli_installs_and_reports_new_version` (the fake release binary records its own `service install`; a record backup exists); with a test service started the way `tests/service.rs` starts one, `update_refuses_while_run_open` (opened with the `/test-hooks/open-run` hook; exit 3 `run_open`), `update_cli_reports_service_verify_failure` (the stand-in codesign fails: the CLI prints `signature_mismatch` from the route and exits 3) and `update_cli_delegates_to_running_service` (the route answers `restarting`, the service exits 75; nothing restarts it in the test, so with `AGENT_OFFICE_TEST_UPDATE_WAIT_MS=500` the CLI exits 4 with `restart_timeout` naming the version it waited for). Run `cargo test` and expect FAIL
- [x] 5.2 Implement `agent-office update` per D9 in a new `cli/update.rs`, added to `AgentCommand` and the module list in `cli/mod.rs`; with the service stopped it holds `<home>/service.lock` while it runs D4 steps 1–4 and writes `update-state.json`, and releases it before running the release's `service install`. Verify `cargo test` passes
- [x] 5.3 Commit "Add agent-office update"

## 6. Browser API

Review tier: T2 (new routes that start an install).

- [x] 6.1 Write the failing tests in `crates/agent-office/tests/browser_api.rs`, against a test service with the feed server and the test key: `api_updates_settings_sets_mode_and_channel` (bad values and unknown fields 422 `invalid_data`), `api_updates_install_refuses_while_run_open` (409 `run_open`), `api_updates_install_refuses_update_running` (the test holds `<home>/update.lock`; 409), `api_updates_install_refuses_nothing_to_install` (no manifest on the channel; 409), `api_updates_routes_need_paired_session` (401 without the cookie, 403 without the header), `api_update_changed_event_is_sent`; added while building: `api_updates_check_answers_the_state`, `api_updates_install_reports_the_checks_refusal` (422 `bad_response`, 422 `bad_signature`, 500 `fetch_failed`) and `api_updates_install_answers_202_and_the_state_follows`. Run `cargo test` and expect FAIL
- [x] 6.2 Implement the three POST routes per D6 in `service/browser_api.rs` (snake_case fields, errors through `UpdateError`). Verify `cargo test` passes
- [x] 6.3 Commit "Add the update routes"

## 7. Mode From the CLI

Review tier: T3 (the owner's gate in front of automatic installs; changes the shared dialog that guards unattended reopen). Replaces the earlier UI group, whose web work was dropped (design D1, replan 12/11/2026).

- [ ] 7.1 Write the failing tests, with the fake dialog `tests/fixtures/fake-osascript.sh` through `AGENT_OFFICE_OSASCRIPT` (its mode file and log set the way `tests/browser_api.rs`'s `Rig` sets them), the feed server and the test key:
  - `crates/agent-office/tests/dialog.rs`: `confirm_passes_its_message_as_argv` (the update message reaches the fake as the argv item after `--`, the script lines and title unchanged), `one_dialog_open_across_both_uses` (a slow unattended dialog is open: an update confirm declines at once without running the fake again). The existing dialog tests stay unchanged and must still pass.
  - `crates/agent-office/tests/service.rs`, on the agent socket: `agent_mode_route_sets_off_and_notify_without_dialog` (no dialog logged, one `update_changed` each), `agent_mode_route_auto_needs_turn_on` (fake `turn-on`: `{mode: "auto", confirmed: true}`, one dialog logged with the update message), `agent_mode_route_auto_declined_keeps_mode` (fake `cancel`: `{mode: "notify", confirmed: false}`, no event), `agent_mode_route_auto_when_auto_shows_no_dialog`, `agent_mode_route_rejects_bad_body` (`{mode: "sometimes"}` and `{mode: "auto", channel: "stable"}` get 422 `invalid_data` and change nothing); extend `update_check_route_answers_over_socket` to the fields `mode`, `channel`, `last_error`, `last_install` and `plist_outdated`. `agent_settings_route_refuses_mode` stays as it is.
  - `crates/agent-office/tests/browser_api.rs`: `api_updates_settings_auto_needs_dialog` (fake `turn-on`: `auto` stored; fake `cancel` with `{mode: "auto", channel: "stable"}`: the mode unchanged, the channel stored, the GET's shape returned); change `api_updates_settings_sets_mode_and_channel` to set the fake to `turn-on` first.
  - `crates/agent-office/tests/cli.rs`, with a test service started the way `tests/service.rs` starts one: `update_mode_auto_confirmed_prints_mode` (prints `{"mode": "auto"}`), `update_mode_auto_declined_exits_3` (stderr `not_confirmed`, mode unchanged), `update_mode_notify_applies_without_dialog`, `update_mode_with_channel_sets_channel_first`; with no service: `update_mode_with_service_stopped_exits_4` (exit 4 `unreachable`, the database untouched, `--channel` not stored), and `update_mode_with_check_or_to_exits_2`; and `update_check_prints_mode_and_last_install` (running service, and the stopped path with `plist_outdated: null`).

  Run `cargo test` and expect FAIL
- [ ] 7.2 Implement design D9 and D6:
  - `service/dialog.rs`: `confirm(program, message)` running the same script, title, limits and parse under the one `OPEN` lock; `confirm_unattended` calls it with `MESSAGE`; add the update message constant.
  - `service/agent_api.rs`: the dialog program in the router's state (`dialog::dialog_program_from_env()`, as the browser router has it); `POST /updates/mode` per D9 (logs the route, the mode asked for, the mode in force and `confirmed`); `/updates/check` answering the extra fields from the state view; fix the `update_settings` doc comment that says the mode is set in the browser only.
  - `service/browser_api.rs`: `POST /api/updates/settings` shows the dialog for `auto` from another mode and stores the mode only on Turn On, the channel either way.
  - `cli/update.rs`: `--mode` (`conflicts_with_all = ["check", "to"]`, values `off`, `notify`, `auto`), checked before the stopped path (service stopped: `CliError::Unreachable`, nothing opened); the 80 s request limit; `not_confirmed` on `confirmed: false` (exit 3, CLI-only, beside `restart_timeout`); the stopped path's `--check` line reading `mode`, `channel`, `last_error` and `last_install` from the store, with `plist_outdated: null`; the module's doc comment.

  Verify `cargo test` passes, `tests/seam.rs` included
- [ ] 7.3 Commit "Set the update mode from the CLI"

## 8. Notifications

Review tier: T1.

- [ ] 8.1 Write the failing tests:
  - `crates/agent-office/tests/notify.rs`, with the recording fake helper, the feed server and the test key: `update_notification_once_per_version`, `update_notification_passed_as_arguments` (the body is "Agent Office 0.1.1-pre.2 is out. Run agent-office update to install it."), `auto_install_notifies_after_restart` (the home is seeded with `update-state.json` naming the running version with `auto: true`).
  - `crates/agent-office/src/update/notice.rs`, with a fake `Notifier`: `failed_preflight_notifies_in_auto_mode` (in-process, since a test service is a dev build and never installs on its own).
  - `crates/agent-office/tests/service.rs`: `auto_install_skips_dev_build` (mode `auto` set in the database before start, short first check and re-look: the feed server's log shows no archive request, and the fake helper got one `post-update`).
  - `crates/agent-office/tests/notifier_bundle.rs`: `notifier_handles_post_update_verb` (`macos/notifier/main.swift` accepts `post-update <title> <body>` and gives that notification no `page` entry, so its click opens nothing).

  Run `cargo test` and expect FAIL
- [ ] 8.2 Implement D8: the `post-update` verb in `macos/notifier/main.swift` (usage line and header comment too; no `page` entry, so the existing click handler opens nothing for it); `Notifier::post_update` with `AppNotifier` and `NoNotifier` in `service/notify.rs`; `update/notice.rs`; the header comment of `tests/fixtures/fake-notifier.sh` naming both verbs. Build the helper with `macos/notifier/build.sh` as `docs/development.md` describes. Verify `cargo test` passes
- [ ] 8.3 Commit "Notify about updates"

## 9. Release Feed

Review tier: T3 (signs what every install trusts; handles the signing secret).

- [ ] 9.1 Prove the signing step before writing it, on the owner's Mac with a throwaway key pair in a temp folder (never the real key): `minisign -S` signs with the password given on standard input and no terminal, and the result verifies both with `minisign -V` and through `minisign-verify` (a scratch run of the manifest code against that key). The throwaway pair and the signatures must be Ed25519 (classic minisign), as the real ones will be: if the installed `minisign` defaults to another algorithm, pass the flag that selects Ed25519, and confirm by reading the public key's algorithm (its first two base64-decoded bytes are `Ed`). **(owner's yes)** only if `minisign` must be installed first. If `minisign` can't sign without a terminal, use `rsign2` and update design D11 and its Assumption
- [ ] 9.2 Write the failing tests in `scripts/release/test.sh`, with a fake `minisign` on `PATH` beside the fake `gh` (it logs its argv, writes a `.minisig`, and fails `-V` for keys it is told to reject; the fake `gh` also serves release lists and assets for the feed): `feed_writes_prerelease_manifest`, `feed_stable_tag_moves_prerelease_forward`, `feed_stable_tag_keeps_newer_prerelease`, `feed_rebuild_skips_unchanged_manifests`, `guard_reports_released_on_rerun`, `feed_uploads_only_after_verify`, `feed_verifies_against_any_listed_key`, `feed_refuses_other_repo`, `feed_versions_compare_as_semver`, `prune_never_deletes_update_feed`. Run `sh scripts/release/test.sh` and expect FAIL
- [ ] 9.3 Implement design D11: `scripts/release/feed.sh` (header comment listing its inputs, like `publish.sh`; rebuilds both manifests from the published releases); `scripts/release/guard.sh` writes `released=true` when it publishes and when it finds the release already out on the same commit; in `scripts/release/prune.sh`, consider only prereleases tagged `v` followed by a version; in `.github/workflows/release.yml`, `AGENT_OFFICE_REPO` set once in the top `env`, the `release` job's `released` output, and a new `feed` job (`needs: release`, runs when `released` is true, `macos-15`, no build, `concurrency: {group: update-feed, cancel-in-progress: false}`, `minisign` from Homebrew, `GH_TOKEN` and the two `UPDATE_SIGNING_KEY` secrets in its feed step only, an `always()` step removing the key file). If Q7 was answered yes, both jobs run in the `release` environment. Verify `sh scripts/release/test.sh` passes
- [ ] 9.4 Commit "Sign and publish the update feed"

## 10. Docs

Review tier: T0.

- [ ] 10.1 Per AGENTS.md, Keeping Docs Current:
  - `docs/operations.md`: the summary line at the top; Upgrade rewritten around self-update (modes, channels, `agent-office update` with `--check`, `--channel`, `--to` and `--mode`, the confirm dialog for Install Automatically, its exit codes including `not_confirmed`, what the guards check, no rollback, nothing extra to install, and that update controls on screen come with the planned menu bar app, `add-menu-bar-app`); Back Up gains the record backups in `<home>/backups/`; Files and Logs gains `update.lock`, `updates/`, `backups/` and `update-state.json`; Troubleshooting gains `fetch_failed` (network, proxy), `bad_signature`, `bad_response`, an outdated plist ("run `agent-office service install`"), and recovering a crash-looping build by hand from a release; Releasing gains the `feed` job (and re-running the workflow to repair the feed), the update signing key (where the secret lives, the `release` environment and tag ruleset, its offline backup, rotating with a second key in `update-keys.pub`), and that `update-feed` must never be deleted.
  - `docs/guide.md`: updates from the owner's side: the update notification and the after-install notices (under Notifications), `agent-office update --check` for the mode, channel and last install, `--mode` and the dialog on the Mac (an agent can ask, only the owner's Turn On switches automatic installs on), and a pointer to the planned menu bar app. There is no Settings section to document.
  - `docs/development.md`: the update test hooks and stand-ins (the feed server, the test key and `regenerate_feed_fixtures`, the fake `codesign` and `launchctl`, `fake_release`, and the fake dialog now also standing in for the update confirm), and the new tests in `scripts/release/test.sh`.
  - `docs/architecture/runtime.md`: the new files, the start-up steps, the checker and automatic-install timers, exit 75 and the KeepAlive restart.
  - `docs/architecture/storage.md`: the two tables and schema 9; rewrite the concurrent-branch paragraph that names `add-self-update`'s planned number.
  - `docs/architecture/flows.md`: the update flow under Install and Upgrade, and the feed's publish flow.
  - `docs/architecture/security.md`: the signed manifest checked before it is read, the built-in keys and where the secret lives, HTTPS only, no token on the Mac, the pinned code signature, the tarball rules, the owner's confirm in front of automatic installs (on both the agent and the browser route), and the new test hooks (the test key only under them).
  - `docs/architecture/concepts.md` and `docs/architecture/bindings/platform/README.md`: the Office Service to Platform contract gains release fetch, signature check and supervised restart; if the Office Service to Platform edge label changes, change it in both `concepts.md` and `docs/architecture/README.md` so the context diagrams stay the same.
  - `docs/architecture/bindings/platform/macos.md`: `codesign`, the platform certificate verifier, the KeepAlive restart on exit 75, `PATH` in the plist, the `post-update` helper verb (whose click opens nothing), and the confirm dialog's second use.
  - `docs/architecture/bindings/agent-host/README.md`: the integration is brought to the binary's version at start; `claude-code.md`: the `plugin.json` version check behind `host::integration_version`.
  - `docs/architecture/README.md`: the Known Gaps entry naming `add-self-update` (the schema count) updated to past tense, the Non-Goals line that calls self-update planned work, and a Known Gaps entry for the proxy setups not supported (PAC, auto-discovery, the bypass list, proxies that need a sign-in).
  - `README.md` only if its pointer changes.
  - `docs/roadmap.md`: the M6 row and the summary, noting that update controls on screen wait for `add-menu-bar-app`.

  Run `sh scripts/docs/check-links.sh`
- [ ] 10.2 Commit "Document updates"

## 11. After the Merge: Live Checks

Review tier: — (machine steps, shown on a checks page).

- [ ] 11.1 Wait for the merge's prerelease and read back that its `feed` job created `update-feed` with `prerelease.json` and its `.minisig`; **(owner's yes)** install the prerelease with the steps in `docs/operations.md` (Upgrade, as the previous build documents it; `service install` rewrites the plist with `PATH`); read back `service status` and the plist's `PATH`
- [ ] 11.2 Run `agent-office update --check` against the installed service: the check succeeds from the LaunchAgent over HTTPS with the built-in key (the D3 Assumption on release asset URLs); read back `channel: "prerelease"`, `mode: "notify"`, `last_error: null` and `plist_outdated: false`
- [ ] 11.3 **(owner's yes)** On the next prerelease, read back that one "Update available" notification posted and that its text says to run `agent-office update` (a click opens nothing); run `agent-office update`; read back the version, the record backup, and `last_install` from `agent-office update --check`, and that a page notification still posts
- [ ] 11.4 When the owner is ready, run `agent-office update --mode auto`: the dialog shows on the owner's Mac and only the owner's Turn On switches it on; read back `mode: "auto"` with `--check`. On the next merge, read back the automatic install, its "Agent Office updated" notification and `last_install`

## Acceptance Commands

From the repo root. This change touches no web file since the replan; the web commands stay as a check that nothing else broke.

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

When the change is archived: move its roadmap row to Done (linking the archive folder) and update the roadmap summary, add its D-numbered decisions (D1–D11) to `docs/decisions/README.md`, and run `sh scripts/docs/check-links.sh` (AGENTS.md, Keeping Docs Current).
