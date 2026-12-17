## MODIFIED Requirements

### Requirement: Verified Before Install
Before anything is replaced, the installer SHALL check the archive's SHA-256 against the manifest's `sha256`, refuse links, hard links and paths outside the one release folder (listed or extracted), check the app and its `agent-office` against the pinned code requirements and that binary's reported version, and run its `service check` on a copy of the live database made on the store thread. Any failure SHALL stop the install with nothing replaced.

#### Scenario: Checksum (`install_refuses_checksum_mismatch`)
- **WHEN** the downloaded archive doesn't match the manifest's `sha256`
- **THEN** the install stops with `checksum_mismatch` and the installed app is unchanged

#### Scenario: Extracted tree checked (`install_checks_extracted_tree`)
- **WHEN** the extracted tree holds a file with a second hard link, or a second top folder
- **THEN** the install stops with `bad_archive` and the installed app is unchanged

#### Scenario: Wrong signature (`install_refuses_unpinned_signature`)
- **WHEN** the downloaded app's `agent-office` is signed ad hoc
- **THEN** the install stops with `signature_mismatch` and the installed app is unchanged

#### Scenario: Real codesign (`real_codesign_rejects_adhoc_binary`, ignored, run by hand)
- **WHEN** the real `codesign` checks an ad hoc signed binary against the pinned requirement
- **THEN** it fails

#### Scenario: Escaping path (`install_refuses_path_outside_release_folder`)
- **WHEN** the tarball lists an entry containing `..`
- **THEN** the install stops with `bad_archive` before extracting

#### Scenario: Link entry (`install_refuses_link_entries`)
- **WHEN** the tarball lists a symlink
- **THEN** the install stops with `bad_archive` before extracting

#### Scenario: Wrong version (`install_refuses_wrong_reported_version`)
- **WHEN** the new binary's `--version` prints another version
- **THEN** the install stops with `wrong_version` and the installed app is unchanged

#### Scenario: Clean retry (`install_retries_same_version_cleanly`)
- **WHEN** an install of a version stopped after downloading and is run again
- **THEN** it downloads into an emptied folder, makes fresh database copies, and succeeds

### Requirement: Swap and Restart
After the checks pass, the installer SHALL write `update-state.json` (`{from, to, started_ms, auto, from_schema, starts: 0}`), swap the checked app into `~/Applications` in one rename and register it again, keep the previous app ("Previous App Kept Until the New Build Serves"), and leave through the normal shutdown path with exit code 75 so the supervisor starts the new binary. If the swap fails it SHALL remove `update-state.json`, record `swap_failed`, clear its hold and keep running.

#### Scenario: Swap (`swap_replaces_binary_and_notifier`)
- **WHEN** a verified release is swapped in temp folders with a fake launchctl
- **THEN** the installed app is the new one, it was registered again, and the old one is kept in the home

#### Scenario: Swap failure (`swap_failure_clears_hold_and_keeps_running`)
- **WHEN** the rename of the app fails
- **THEN** the old app is whole, `update-state.json` is gone, `last_install` records `swap_failed`, the hold and `installing` are cleared, and the service keeps serving

#### Scenario: CLI install with the service stopped (`update_cli_installs_and_reports_new_version`)
- **WHEN** `agent-office update` installs an available release while the service isn't running
- **THEN** it runs the release's own `service install`, prints the new version, and a record copy of the database exists

#### Scenario: Service-side failure reaches the CLI (`update_cli_reports_service_verify_failure`)
- **WHEN** `agent-office update` asks the running service and the download fails its code signature check
- **THEN** the CLI prints `signature_mismatch` and exits 3, and nothing is replaced

#### Scenario: CLI asks the running service (`update_cli_delegates_to_running_service`)
- **WHEN** `agent-office update` runs while the service is running
- **THEN** the service runs the install and exits with code 75, and the CLI waits for `/ping` to answer with the new version, reporting `restart_timeout` with that version when nothing restarts it

### Requirement: Integration Brought to Version at Start
At every start, when the running executable is the installed binary (`service-lifecycle`, "Paths and Overrides") and the agent host's integration installed in that home carries a version other than the binary's, the service SHALL write its own integration and ask the agent host to refresh it, logging any warnings and without delaying serving. A service run from anywhere else SHALL leave the integration alone.

#### Scenario: Installed binary rewrites it (`start_rewrites_plugin_when_version_differs`)
- **WHEN** a copy of the built binary in a test app's `Contents/MacOS/` starts as the installed binary, the home's integration carries another version, and a fake host program is on `PATH`
- **THEN** the integration is rewritten at the binary's version and the fake was asked to refresh it

#### Scenario: Dev run leaves it alone (`start_leaves_integration_alone_outside_home_bin`)
- **WHEN** the service starts from the build folder and the home's integration carries another version
- **THEN** the integration is unchanged and no host program runs

### Requirement: Install Floor
An install SHALL be above the version the installed binary reports. When that binary is missing or reports none, the service SHALL compare with its own version, since it swaps only when it runs as that binary, and the CLI's own path SHALL take any release as newer.

#### Scenario: Floor without an installed version (`service_floor_falls_back_to_own_version`)
- **WHEN** the installed binary reports no version, or is missing
- **THEN** the service compares with its own version, and the CLI's own path takes any release as newer

### Requirement: Update Command Input and Build
`--to` SHALL take only a semver version of at most 64 bytes, else exit 2. With the service stopped and test hooks off, the command SHALL run only as the installed binary or a build whose version that binary reports, `--check` included; any other build SHALL be refused with `nothing_to_install` before the store is opened, since opening it migrates it.

#### Scenario: Bad version (`update_to_refuses_bad_version_as_usage_error`)
- **WHEN** `--to` is not a version, empty, or longer than 64 bytes
- **THEN** the command exits 2 and creates nothing

#### Scenario: Another build (`update_cli_refuses_other_build_on_stopped_path`)
- **WHEN** a build other than the installed one runs `agent-office update` or `--check` with the service stopped and test hooks off, and again once the installed binary reports this build's version
- **THEN** the first exits 3 with `nothing_to_install` "run the installed agent-office" before the store or lock is created, and the second checks

### Requirement: Update Test Hooks
`UpdateConfig` SHALL read the timings `AGENT_OFFICE_UPDATE_FIRST_CHECK_MS`, `_CHECK_MS`, `_RELOOK_MS`, `_FETCH_MS` and `_DOWNLOAD_MS`, and `AGENT_OFFICE_TEST_FEED_URL`, `AGENT_OFFICE_TEST_UPDATE_PUBKEY`, `AGENT_OFFICE_TEST_CODESIGN` and `AGENT_OFFICE_TEST_LAUNCHCTL` only with test hooks on, and nothing with them off. `AGENT_OFFICE_TEST_LAUNCHCTL` SHALL stand in for both `launchctl` and `lsregister`; with test hooks on, the update code SHALL never run the real ones.

#### Scenario: Overrides need test hooks (`update_overrides_need_test_hooks`)
- **WHEN** the config is built from variables that set `AGENT_OFFICE_UPDATE_CHECK_MS=1` and `AGENT_OFFICE_TEST_FEED_URL`, with test hooks off
- **THEN** it has the 6-hour interval and the GitHub feed over HTTPS, while the same variables with test hooks on give 1 ms and the test feed

#### Scenario: One stand-in for launchctl and lsregister (`swap_uses_launchctl_stand_in`)
- **WHEN** a test service swaps in a release with `AGENT_OFFICE_TEST_LAUNCHCTL` set, and another with test hooks on and it unset
- **THEN** the first stand-in logged `lsregister -f` for the installed app's path, and the second swap stops with `swap_failed` before the app is replaced, running neither real tool

### Requirement: Install Gate and Refusals
An asked-for install SHALL refuse before downloading, in this order: `update_running` while another install holds the lock, `run_open` while an unattended run is open, any error of the install's own manifest check, then `nothing_to_install` when the manifest names nothing above the installed binary's version, or not the `--to` version. Once an install has passed its gate, checked again under the run hold, no unattended run SHALL start until it restarts the service or stops.

#### Scenario: Refusal order (`install_refusals_in_order`)
- **WHEN** an install is asked for with the lock held and a run open, then with only a run open, then with neither and a manifest signed by an unknown key, then with a good manifest naming nothing newer
- **THEN** it refuses with `update_running`, then `run_open`, then `bad_signature`, then `nothing_to_install`

#### Scenario: Compared with the installed binary (`install_compares_with_installed_binary`)
- **WHEN** a dev service without test hooks is asked to install `0.2.0` while the installed binary reports `0.3.0`
- **THEN** it refuses with `nothing_to_install` and downloads nothing

#### Scenario: Store-only runs count (`gate_sees_store_only_runs`)
- **WHEN** a run is opened only in the store, as `/test-hooks/open-run` does, with the runner's map empty
- **THEN** the gate and the early refusal both report `run_open`

#### Scenario: Gate checked again under the hold (`quiet_gate_rechecked_before_swap`)
- **WHEN** a run opens between preflight and the gate
- **THEN** nothing is replaced, the install stops with `run_open`, and the hold is cleared

#### Scenario: Held after the gate (`no_run_opens_after_gate`)
- **WHEN** an answer that would start an unattended run arrives after an install has passed its gate
- **THEN** no run starts before the restart

#### Scenario: Hold cleared (`cleared_hold_lets_runs_start_again`)
- **WHEN** new runs are held as an install's gate holds them (through `/test-hooks/hold-runs`) while a run finishes and an answer waits, and the hold is then cleared
- **THEN** the finishing run is closed normally and the waiting answer starts its run once the hold clears

#### Scenario: Second installer (`second_installer_refuses_update_running`)
- **WHEN** an install is asked for while another holds the lock
- **THEN** it refuses with `update_running`

### Requirement: Install Outcome Recorded at Start
Besides the start guard's steps ("Start Guard Arming and Counting"), a starting service SHALL read `update-state.json` once, before serving: it SHALL record `installed` in `last_install` when its own version is `to`, else `not_applied`, and delete the file. A missing file SHALL record nothing; a garbled one SHALL record nothing and be deleted.

#### Scenario: Outcome recorded once (`restart_records_outcome_once`)
- **WHEN** the new service starts with `update-state.json` naming its own version
- **THEN** it records `installed` and removes the file, and a second start records nothing

#### Scenario: Other version (`restart_records_not_applied_for_other_version`)
- **WHEN** the service starts with `update-state.json` naming a version other than its own
- **THEN** it records `not_applied` and removes the file

#### Scenario: Garbled file (`restart_ignores_garbled_state_file`)
- **WHEN** the service starts with an `update-state.json` that isn't valid JSON
- **THEN** it records nothing, removes the file and serves normally

## ADDED Requirements

### Requirement: Previous App Kept Until the New Build Serves
The installing build SHALL keep the app it replaces at `<home>/updates/previous/Agent Office.app`, replacing any earlier copy (moved from the release path after the swap, or copied across volumes). If keeping it fails the install SHALL go on without it. A start that reaches serving and `service uninstall` SHALL remove the kept copy; `service install` SHALL remove it unless `update-state.json` names the installing build as `to` with `from_schema` set.

#### Scenario: Kept after the swap (`swap_keeps_previous_app_in_home`)
- **WHEN** a verified release is swapped in temp folders
- **THEN** the old app is at `<home>/updates/previous/Agent Office.app` and no other copy of it is in the applications folder

#### Scenario: Removed on a clean start (`clean_start_removes_previous_app`)
- **WHEN** the new build starts with a kept copy and `update-state.json` naming its own version, and reaches serving
- **THEN** it records `installed`, and the kept copy and the state file are gone

### Requirement: CLI Keeps the Previous App on Its Own Path
With the service stopped, `agent-office update` SHALL write `update-state.json` with `from_schema` and `starts: 0`, then move the installed app to `<home>/updates/previous/Agent Office.app`, then run the release's `service install`. Before any bootstrap of the old plist after a failure, it SHALL boot the job out and put the kept app back, swapping it in when something holds its place.

#### Scenario: Kept by the CLI (`update_cli_keeps_previous_app`)
- **WHEN** `agent-office update` installs a release with the service stopped
- **THEN** the old app is kept in the home and the state file names `from_schema`

#### Scenario: Release install fails (`update_cli_restores_app_when_release_install_fails`)
- **WHEN** the release's `service install` exits non-zero, once before and once after placing the new app
- **THEN** each time the old app is back in the applications folder before the plist is bootstrapped again

#### Scenario: The release's install keeps it (`release_install_keeps_previous_for_its_own_update`)
- **WHEN** `service install` runs from a release whose version `update-state.json` names as `to` with `from_schema`
- **THEN** the kept copy stays, and the new service starts armed

### Requirement: Start Guard Arming and Counting
After the lock and the port bind, before opening the store, a service SHALL arm the start guard when `update-state.json` names its version as `to` with `from_schema`, a kept app exists, and the file can be written with `starts` one higher; else it starts unarmed. When `starts` reaches 3 it SHALL try to put the previous app back; if the schema moved, can't be read, or `start_failed` is set, it SHALL open the store as usual. A signal stop before serving SHALL take its count back.

#### Scenario: Third start reverts (`third_unserved_start_reverts`)
- **WHEN** an armed build starts with `starts` already 2 and the schema unchanged, and again with the schema moved
- **THEN** the first puts the previous app back without opening the store, and the second opens the store as usual

#### Scenario: Not armed (`guard_not_armed_without_previous_or_schema`)
- **WHEN** the state file lacks `from_schema`, or no kept copy exists, or `to` names another version
- **THEN** nothing is counted or put back, and the start is fail-forward as before

#### Scenario: Lock and port don't count (`lock_clash_and_port_bind_never_count`)
- **WHEN** an armed build fails with `AlreadyRunning`, again with the port held, and again stopped by SIGTERM before serving
- **THEN** `starts` is unchanged and nothing is put back

### Requirement: Start Guard Puts the Previous App Back
When a start armed in this process fails before serving (an error or a panic, caught while the lock is held), or on the 3rd unserved start, it SHALL read `user_version` read-only, with a busy timeout. When that equals `from_schema` it SHALL write `reverted`, put the kept app back (one swap; a copy first across volumes; a rename when none is installed), register it, remove the failed app, and exit 75.

#### Scenario: Store open fails (`failed_open_puts_previous_back`)
- **WHEN** an armed test build fails with `AGENT_OFFICE_TEST_FAIL_START=before_open`, and again with `panic`
- **THEN** each time the previous app is installed again, `reverted` is in the state file, and the exit code is 75

#### Scenario: Not armed here (`unarmed_start_error_never_reverts`)
- **WHEN** a build named as `to` fails before arming, with its config, its socket or the lock
- **THEN** nothing is put back or set aside

#### Scenario: Revert fails (`revert_failure_reports_once`)
- **WHEN** putting the kept app back fails
- **THEN** `reverted` is cleared, `start_failed` names `revert_failed`, one notice is posted across restarts, and each start exits 1

#### Scenario: Old build records it (`old_build_records_not_applied_after_revert`)
- **WHEN** the previous build starts after a revert
- **THEN** it records `not_applied` and serves

### Requirement: A Reverted Update Is Set Aside and Noticed
When a starting service records `not_applied` and `update-state.json` carries `reverted`, it SHALL set that version aside and post one "Update didn't take" notice in place of any other update notice, whether the install was automatic or asked for. With `start_failed` set it SHALL post none. `agent-office update --to` can still install it.

#### Scenario: Asked install reverted (`reverted_asked_install_sets_aside_and_notifies`)
- **WHEN** the old build starts after a revert of an install the owner asked for
- **THEN** the version is set aside and exactly one "Update didn't take" notice is posted

### Requirement: A Start That Moved the Schema Is Reported Once
When an armed start fails and `user_version` differs from `from_schema`, it SHALL NOT put the previous app back: it SHALL write `start_failed` (`{reason, schema}`), post one "Update couldn't start" notice unless the file marks it posted, mark it posted, and exit 1 so the supervisor keeps restarting it. When `user_version` can't be read it SHALL exit 1 and decide again on the next start.

#### Scenario: Schema moved (`moved_schema_reports_once_and_keeps_restarting`)
- **WHEN** an armed test build fails with `AGENT_OFFICE_TEST_FAIL_START=after_migrate` three times
- **THEN** the previous app isn't put back, exactly one "Update couldn't start" notice is posted, `start_failed` names the schema, and each start exits 1 after trying the store again

#### Scenario: Crash loop after the schema moved (`unserved_starts_with_moved_schema_report_once`)
- **WHEN** an armed build that has moved the schema reaches its 3rd unserved start, and again on its 4th
- **THEN** `start_failed` names `unserved_starts`, exactly one "Update couldn't start" is posted, and each start opens the store

#### Scenario: Busy database (`busy_schema_read_decides_next_start`)
- **WHEN** the read-only `user_version` read meets a locked database past its busy timeout
- **THEN** nothing is put back or recorded, and the start exits 1

### Requirement: Start Guard Test Hooks
`AGENT_OFFICE_TEST_FAIL_START` (`before_open`, `after_migrate` or `panic`) and `AGENT_OFFICE_TEST_CROSS_VOLUME` (the CLI path treats the home as on another volume) SHALL be read only with test hooks on; with them off, a start SHALL never fail on purpose and the volumes are compared. The guard and the swap SHALL take the applications folder from the same `Targets`.

#### Scenario: Hooks off (`start_guard_overrides_need_test_hooks`)
- **WHEN** a build with test hooks off starts with `AGENT_OFFICE_TEST_FAIL_START=before_open`
- **THEN** it starts normally
