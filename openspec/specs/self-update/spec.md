# self-update Specification

## Purpose

Keeps an installed Agent Office current: checks a signed update feed over HTTPS, tells the owner when a newer release is out, and installs it only after checking its signature, checksum, code signature and database compatibility, by hand or, once the owner confirms it, automatically.

## Requirements

### Requirement: Update Setting
The service SHALL keep an update mode (`off`, `notify` or `auto`, default `notify`) and a channel (`stable` or `prerelease`). Until the owner picks a channel, it SHALL read as `prerelease` for a prerelease or dev build and `stable` otherwise, and SHALL report that it isn't picked yet. A change that alters the stored setting SHALL send one `UpdateChanged` after it commits; a change to the value already stored SHALL send nothing.

#### Scenario: Defaults (`update_setting_defaults_follow_build`)
- **WHEN** a new database is read as a prerelease build and then as a stable build
- **THEN** the mode is `notify`, the channel reads `prerelease` and then `stable`, and `channel_picked` is false both times

#### Scenario: One event per real change (`set_update_mode_sends_event_once`)
- **WHEN** the mode is set to `auto` twice in a row
- **THEN** subscribers receive one `UpdateChanged`, after the first write commits

#### Scenario: Set-aside versions kept (`skipped_versions_round_trip`)
- **WHEN** two versions are added to the set-aside list and the state is read back
- **THEN** both are listed

### Requirement: Update Check
The service SHALL check 2 minutes after start, every 6 hours unless the mode is `off`, and when asked, by fetching its channel's signed manifest from the `update-feed` release, with no GitHub API call or token. A 404 SHALL mean no release on that channel yet. A failure SHALL record `fetch_failed`, `bad_signature` or `bad_response` with a one-line detail holding no URL query, keeping what was last found; an asked-for check SHALL answer with that state.

#### Scenario: Fetch failure (`check_records_fetch_failed`)
- **WHEN** the manifest fetch gets HTTP 503
- **THEN** `last_error` is `fetch_failed` with a detail naming the status, and the last found release stays

#### Scenario: Error keeps the last find (`check_keeps_last_found_on_error`)
- **WHEN** a check finds `0.2.0-pre.4` and the next one gets validly signed bytes that aren't JSON
- **THEN** `last_error` is `bad_response` and the latest release is still `0.2.0-pre.4`

#### Scenario: Nothing on the channel yet (`check_treats_missing_manifest_as_no_release`)
- **WHEN** the channel's manifest answers 404
- **THEN** no release is available and `last_error` is null

#### Scenario: Timer off (`check_timer_stops_when_off`)
- **WHEN** the mode is `off`
- **THEN** no timed check runs, and an asked-for check still runs one

### Requirement: Signed Manifest
Before parsing, a check SHALL verify the manifest's signature with a built-in key, else record `bad_signature`. The manifest SHALL hold schema 1, the channel asked for, a semver `version` (no prerelease on `stable`), `tag` `v<version>`, this architecture's `asset`, `url` `https://github.com/<repo>/releases/download/<tag>/<asset>`, a `sha256` and a `size` up to 256 MiB, else `bad_response`. An update SHALL be available only above the running version and when not set aside.

#### Scenario: Signature before parsing (`check_verifies_before_parsing`)
- **WHEN** bytes that aren't JSON arrive with a signature from a key that isn't built in
- **THEN** the check records `bad_signature`, not `bad_response`

#### Scenario: Either rotation key (`embedded_keys_accept_either_key`)
- **WHEN** the key file holds two keys and a manifest is signed with the second
- **THEN** the signature verifies

#### Scenario: Wrong channel (`manifest_rejects_channel_mismatch`)
- **WHEN** a validly signed `prerelease` manifest is served as the `stable` one
- **THEN** the check records `bad_response` and nothing is available

#### Scenario: Prerelease on Stable (`manifest_stable_refuses_prerelease_version`)
- **WHEN** a signed `stable` manifest names `0.2.0-pre.4`
- **THEN** the check records `bad_response`

#### Scenario: Foreign link (`manifest_rejects_foreign_url`)
- **WHEN** a signed manifest's `url` points outside `https://github.com/<repo>/releases/download/`
- **THEN** the check records `bad_response`

#### Scenario: Tag or asset mismatch (`manifest_rejects_mismatched_tag_or_asset`)
- **WHEN** a signed manifest's `tag` or `asset` doesn't match its `version`
- **THEN** the check records `bad_response`

#### Scenario: Dev build sees any release (`manifest_offers_release_over_dev_build`)
- **WHEN** the running build is `0.0.0-dev+abc1234` and the manifest names `0.1.0`
- **THEN** the update is available

#### Scenario: Not newer (`manifest_not_available_at_or_below_running`)
- **WHEN** the manifest names the running version or an older one
- **THEN** no update is available

#### Scenario: Set-aside version (`manifest_ignores_skipped_version`)
- **WHEN** the manifest's version is in the set-aside list
- **THEN** no update is available for it

### Requirement: Fetching Over HTTPS
Every update fetch SHALL use HTTPS, refusing a redirect to anything else, with certificates checked by the operating system's trust store and proxies from the environment or macOS's manual settings, and SHALL run no other program. The manifest and its signature SHALL each be limited to 30 s and 64 KiB, and the archive to 120 s and the manifest's `size`; a body past its cap SHALL stop the fetch.

#### Scenario: Plain HTTP refused (`http_client_refuses_plain_http`)
- **WHEN** the client built without test hooks is asked for an `http://` URL on a local server
- **THEN** it fails and the server sees no request

#### Scenario: Body past its cap (`http_get_stops_past_cap`)
- **WHEN** the real client fetches a body one byte longer than its cap from the feed server
- **THEN** the fetch fails

#### Scenario: Download past its cap (`http_download_stops_past_cap_and_removes_file`)
- **WHEN** the real client downloads a file one byte longer than its cap
- **THEN** the download fails and no file is left behind

#### Scenario: Time limit (`http_times_out`)
- **WHEN** the feed server stalls past a time limit shortened under test hooks
- **THEN** the fetch fails with a timeout

#### Scenario: Archive past its size (`download_stops_past_manifest_size`)
- **WHEN** the archive served is one byte longer than the manifest's `size`
- **THEN** the install stops with `download_failed`, nothing is replaced, and the partial file is removed

### Requirement: Verified Before Install
Before anything is replaced, the installer SHALL check the archive's SHA-256 against the manifest's `sha256`, refuse links, hard links and paths outside the one release folder (listed or extracted), check the binary and the notifier against the pinned code requirements and the binary's reported version, and run the new binary's `service check` on a copy of the live database made on the store thread. Any failure SHALL stop the install with nothing replaced.

#### Scenario: Checksum (`install_refuses_checksum_mismatch`)
- **WHEN** the downloaded archive doesn't match the manifest's `sha256`
- **THEN** the install stops with `checksum_mismatch` and the installed binary is unchanged

#### Scenario: Extracted tree checked (`install_checks_extracted_tree`)
- **WHEN** the extracted tree holds a file with a second hard link, or a second top folder
- **THEN** the install stops with `bad_archive` and the installed binary is unchanged

#### Scenario: Wrong signature (`install_refuses_unpinned_signature`)
- **WHEN** the downloaded binary is signed ad hoc
- **THEN** the install stops with `signature_mismatch` and the installed binary is unchanged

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
- **THEN** the install stops with `wrong_version` and the installed binary is unchanged

#### Scenario: Clean retry (`install_retries_same_version_cleanly`)
- **WHEN** an install of a version stopped after downloading and is run again
- **THEN** it downloads into an emptied folder, makes fresh database copies, and succeeds

### Requirement: Failed Versions Held Back
A version whose `service check` failed SHALL be set aside, so no automatic install tries it again; so SHALL a version an automatic install's swap failed on (`swap_failed`) or that didn't take after the restart (`not_applied`), in the same write that records the outcome. `agent-office update --to <version>` can still install a set-aside version. Any other stop once the download has started, and an automatic install's stop at its gate, SHALL hold the version back until the next timed check.

#### Scenario: Preflight fails (`install_sets_aside_failed_preflight`)
- **WHEN** the new binary's `service check` exits 1 on the database copy
- **THEN** nothing is replaced, the install stops with `preflight_failed`, the version is set aside, and later automatic installs skip it

#### Scenario: Automatic swap didn't take (`auto_swap_failed_sets_aside_and_notifies`, `auto_not_applied_sets_aside_and_notifies`)
- **WHEN** an automatic install stops with `swap_failed`, or the start after one records `not_applied`
- **THEN** the version is set aside and the next re-look doesn't try it again

#### Scenario: Other failure (`failed_verify_holds_until_next_check`)
- **WHEN** a version fails its signature check in `auto` mode
- **THEN** it isn't downloaded again until the next timed check

#### Scenario: Local failure (`auto_install_failing_after_download_is_held`)
- **WHEN** an automatic install stops because its record backup can't be written
- **THEN** the loop's gate sees nothing available and nothing is downloaded again until the next timed check

#### Scenario: Gate stop (`auto_gate_stop_holds_version`)
- **WHEN** an automatic install stops with `run_open` at the gate under the run hold
- **THEN** the version isn't downloaded again until the next timed check

### Requirement: Record Backups
Before the swap, the installer SHALL write a copy of the live database to `<home>/backups/agent-office-pre-<version>.sqlite`, replacing a file of the same name, and SHALL keep the newest 3. Every copy SHALL be made by `VACUUM INTO` on the store's own connection, on the store thread (`Store::vacuum_into`). Nothing SHALL restore from them. The preflight's copy SHALL be removed once its check has run, pass or fail.

#### Scenario: Copy through the store (`vacuum_into_writes_a_consistent_copy`)
- **WHEN** `Store::vacuum_into` writes a copy while the store holds a page
- **THEN** the copy opens as a database at the same schema holding that page

#### Scenario: Preflight copy removed (`preflight_removes_database_copy`)
- **WHEN** the preflight passes, and in a second run fails
- **THEN** both times `<home>/updates/<version>/check/` is gone afterwards

#### Scenario: Newest three (`backup_keeps_newest_three`)
- **WHEN** four installs each write a record backup
- **THEN** only the newest three backups remain

### Requirement: Install Progress Is Stored
An install in the service SHALL set `installing` once its early refusals pass and clear it on every path that doesn't restart; every start SHALL clear it before anything reads the update state. Clearing it and recording `last_install` SHALL be one write and one `UpdateChanged`. An asked-for install (the CLI or the install routes) SHALL record every outcome past the lock but `nothing_to_install`; an automatic install, only those past both gates. Dropping its caller SHALL NOT stop an install.

#### Scenario: Failure clears it (`install_failure_clears_installing`)
- **WHEN** an install stops with `signature_mismatch`, then another is refused with `run_open`, then another with `nothing_to_install`
- **THEN** after the first `installing` is null, `last_install` records `signature_mismatch`, and three `UpdateChanged` events were sent (the check's, setting `installing`, the end); the second sends one and records `run_open`; the third sends only its check's and leaves `last_install` as it was

#### Scenario: Cancelled caller or task (`install_cancelled_clears_hold_and_installing`)
- **WHEN** the caller of an install is dropped after the gate, and in a second run the install task itself is aborted during download
- **THEN** the first install runs on to its own outcome as if the caller were still there, and after the abort the hold and `installing` are cleared, `last_install` records `cancelled`, and the update lock is free

#### Scenario: Cleared at start (`installing_cleared_at_start`)
- **WHEN** the service starts with `installing` left set in the database
- **THEN** `GET /api/updates` reports `installing: null` from the first request

### Requirement: Swap and Restart
After the checks pass, the installer SHALL replace the notifier, write `update-state.json` (`{from, to, started_ms, auto}`), then write the binary through a temp file renamed into place (last, so a failure leaves the old binary in place and removes `update-state.json`), and leave through the normal shutdown path with exit code 75 so the supervisor starts the new binary. If any of these fails it SHALL record `swap_failed`, clear its hold and keep running. Nothing SHALL be rolled back.

#### Scenario: Swap (`swap_replaces_binary_and_notifier`)
- **WHEN** a verified release is swapped in a temp home with a fake launchctl
- **THEN** `<home>/bin/agent-office` and the notifier are the new ones and the notifier was registered again

#### Scenario: Swap failure (`swap_failure_clears_hold_and_keeps_running`)
- **WHEN** the rename of the binary fails
- **THEN** `last_install` records `swap_failed`, the hold and `installing` are cleared, and the service keeps serving

#### Scenario: CLI install with the service stopped (`update_cli_installs_and_reports_new_version`)
- **WHEN** `agent-office update` installs an available release while the service isn't running
- **THEN** it runs the release's own `service install`, prints the new version, and a record copy of the database exists

#### Scenario: Service-side failure reaches the CLI (`update_cli_reports_service_verify_failure`)
- **WHEN** `agent-office update` asks the running service and the download fails its code signature check
- **THEN** the CLI prints `signature_mismatch` and exits 3, and nothing is replaced

#### Scenario: CLI asks the running service (`update_cli_delegates_to_running_service`)
- **WHEN** `agent-office update` runs while the service is running
- **THEN** the service runs the install and exits with code 75, and the CLI waits for `/ping` to answer with the new version, reporting `restart_timeout` with that version when nothing restarts it

### Requirement: Install Outcome Recorded at Start
A starting service SHALL read `update-state.json` once, before serving: it SHALL record `installed` in `last_install` when its own version is `to`, else `not_applied`, and delete the file. A missing file SHALL record nothing; a garbled one SHALL record nothing and be deleted.

#### Scenario: Outcome recorded once (`restart_records_outcome_once`)
- **WHEN** the new service starts with `update-state.json` naming its own version
- **THEN** it records `installed` and removes the file, and a second start records nothing

#### Scenario: Other version (`restart_records_not_applied_for_other_version`)
- **WHEN** the service starts with `update-state.json` naming a version other than its own
- **THEN** it records `not_applied` and removes the file

#### Scenario: Garbled file (`restart_ignores_garbled_state_file`)
- **WHEN** the service starts with an `update-state.json` that isn't valid JSON
- **THEN** it records nothing, removes the file and serves normally

### Requirement: Update Start-Up Steps
On the store thread, after open runs are closed and before any request or the sweeper, the service SHALL clear `installing` and record any update outcome. After the notifier starts, it SHALL in turn post the notice for an automatic install that just finished, compare the plist, start the integration check in the background, and start the update checker and the automatic-install loop. Serving SHALL NOT wait for the integration check.

#### Scenario: Start-up order (`installing_cleared_at_start`, `auto_install_notifies_after_restart`, `start_rewrites_plugin_when_version_differs`)
- **WHEN** the service starts with `installing` set and an `update-state.json` from an automatic install of its own version, as the installed binary with an integration of another version
- **THEN** the first request reads `installing: null`, one "Agent Office updated" notice is posted, and the integration is rewritten without delaying the first request

### Requirement: Integration Brought to Version at Start
At every start, when the running executable is `<home>/bin/agent-office` and the agent host's integration installed in that home carries a version other than the binary's, the service SHALL write its own integration and ask the agent host to refresh it, logging any warnings and without delaying serving. A service run from anywhere else SHALL leave the integration alone.

#### Scenario: Installed binary rewrites it (`start_rewrites_plugin_when_version_differs`)
- **WHEN** a copy of the built binary in the temp home's `bin/` starts, the home's integration carries another version, and a fake host program is on `PATH`
- **THEN** the integration is rewritten at the binary's version and the fake was asked to refresh it

#### Scenario: Dev run leaves it alone (`start_leaves_integration_alone_outside_home_bin`)
- **WHEN** the service starts from the build folder and the home's integration carries another version
- **THEN** the integration is unchanged and no host program runs

### Requirement: Quiet Moments for Automatic Install
In `auto` mode the service SHALL install an available release only when the build isn't a dev build and runs as the installed binary (outside test hooks), no unattended run is open (store or runner), and no person-made answer was made in the last 10 minutes, looking again every 5 minutes otherwise. The loop SHALL check this gate from stored state before calling the installer, reading only the mode outside `auto`, so a deferral takes no lock, makes no request, records nothing and sends no event.

#### Scenario: Waits for a run (`auto_install_waits_for_open_run`)
- **WHEN** an update is available in `auto` mode while an unattended run is open
- **THEN** nothing is installed while the run is open, and the first re-look after it closes installs

#### Scenario: Waits for quiet answers (`auto_gate_waits_ten_quiet_minutes`)
- **WHEN** a person-made answer was made 9 minutes ago and none since
- **THEN** the gate refuses, and a minute later it allows

#### Scenario: Only person-made answers count (`last_person_answer_ms_ignores_agent_answers`)
- **WHEN** a person-made answer is made at 1000 and an agent-made one at 2000
- **THEN** `Store::last_person_answer_ms` returns 1000

#### Scenario: Deferral records nothing (`auto_install_deferred_records_nothing`)
- **WHEN** the automatic loop is held back by an open run on three re-looks
- **THEN** `last_install` is unchanged, no `UpdateChanged` is sent, the update lock is never taken and no request is made

#### Scenario: Not the installed binary (`auto_install_waits_when_not_running_installed`)
- **WHEN** an update is available in `auto` mode and the service isn't running as the installed binary
- **THEN** the gate waits before anything is downloaded, and nothing is set aside, recorded or posted

#### Scenario: Only the mode outside auto (`quiet_reads_only_the_mode_unless_auto`)
- **WHEN** the loop looks in `off` and `notify` mode
- **THEN** the gate refuses on the mode and the runs are never read

#### Scenario: Never over a dev build (`auto_install_skips_dev_build`)
- **WHEN** the running build is a dev build in `auto` mode
- **THEN** it posts "Update available" but never downloads or installs on its own

### Requirement: Install Gate and Refusals
An asked-for install SHALL refuse before downloading, in this order: `update_running` while another install holds the lock, `run_open` while an unattended run is open, any error of the install's own manifest check, then `nothing_to_install` when the manifest names nothing above the installed binary's version, or not the `--to` version. Once an install has passed its gate, checked again under the run hold, no unattended run SHALL start until it restarts the service or stops.

#### Scenario: Refusal order (`install_refusals_in_order`)
- **WHEN** an install is asked for with the lock held and a run open, then with only a run open, then with neither and a manifest signed by an unknown key, then with a good manifest naming nothing newer
- **THEN** it refuses with `update_running`, then `run_open`, then `bad_signature`, then `nothing_to_install`

#### Scenario: Compared with the installed binary (`install_compares_with_installed_binary`)
- **WHEN** a dev service without test hooks is asked to install `0.2.0` while `<home>/bin/agent-office` reports `0.3.0`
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

### Requirement: Install Floor
An install SHALL be above the version `<home>/bin/agent-office --version` reports. When that binary is missing or reports none, the service SHALL compare with its own version, since it swaps only when it runs as that binary, and the CLI's own path SHALL take any release as newer.

#### Scenario: Floor without an installed version (`service_floor_falls_back_to_own_version`)
- **WHEN** `<home>/bin/agent-office` reports no version, or is missing
- **THEN** the service compares with its own version, and the CLI's own path takes any release as newer

### Requirement: Update Command
`agent-office update` SHALL install the available release; `--check` SHALL only check and print `version`, `latest`, `available`, `mode`, `channel`, `last_error`, `last_install` and `plist_outdated`; `--channel` SHALL pick the channel first; `--to <version>` SHALL install that release even when it was set aside, but only when the channel's manifest names it, and SHALL refuse any other version, or one at or below the installed one, with `nothing_to_install`.

#### Scenario: Channel first (`update_channel_sets_channel_first`)
- **WHEN** `agent-office update --check --channel stable` runs on a prerelease channel
- **THEN** the channel is stored as `stable` before the check, which fetches `stable.json`

#### Scenario: The channel route refuses the mode (`agent_settings_route_refuses_mode`)
- **WHEN** a request on the agent socket's `/updates/settings` carries `mode`
- **THEN** it gets 422 `invalid_data` and the mode is unchanged

#### Scenario: Check only (`update_check_prints_without_installing`)
- **WHEN** `agent-office update --check` runs with a newer release out
- **THEN** it prints `available: true` and installs nothing

#### Scenario: Check shows the mode and last install (`update_check_prints_mode_and_last_install`)
- **WHEN** `agent-office update --check` runs after a failed install, once against the running service and once with it stopped
- **THEN** both lines carry the mode, the channel and that `last_install`, and the stopped one has `plist_outdated: null`

#### Scenario: Older version refused (`update_to_refuses_older_version`)
- **WHEN** `agent-office update --to` names a version at or below the installed binary's
- **THEN** it exits 3 with `nothing_to_install` and downloads nothing

#### Scenario: No installed service here (`update_cli_refuses_home_without_service`)
- **WHEN** `agent-office update` runs with the service stopped on a home that is missing, has no installed binary, or whose LaunchAgent is missing or runs another home
- **THEN** it exits 3 with `nothing_to_install` before fetching anything, and creates and records nothing

#### Scenario: Run open (`update_refuses_while_run_open`)
- **WHEN** `agent-office update` asks the running service while an unattended run is open
- **THEN** it exits 3 with `run_open` and nothing is downloaded

### Requirement: Update Command Input and Build
`--to` SHALL take only a semver version of at most 64 bytes, else exit 2. With the service stopped and test hooks off, the command SHALL run only as `<home>/bin/agent-office` or a build whose version that binary reports, `--check` included; any other build SHALL be refused with `nothing_to_install` before the store is opened, since opening it migrates it.

#### Scenario: Bad version (`update_to_refuses_bad_version_as_usage_error`)
- **WHEN** `--to` is not a version, empty, or longer than 64 bytes
- **THEN** the command exits 2 and creates nothing

#### Scenario: Another build (`update_cli_refuses_other_build_on_stopped_path`)
- **WHEN** a build other than the installed one runs `agent-office update` or `--check` with the service stopped and test hooks off, and again once the installed binary reports this build's version
- **THEN** the first exits 3 with `nothing_to_install` "run the installed agent-office" before the store or lock is created, and the second checks

### Requirement: Update Mode From the CLI
`agent-office update --mode off|notify|auto` SHALL set the mode through the running service's `POST /updates/mode`, after `--channel` when both are given, and SHALL be a usage error with `--check` or `--to`. With the service stopped it SHALL exit 4 and store nothing. When the owner doesn't confirm `auto`, it SHALL exit 3 with `not_confirmed` and the mode SHALL stay as it was.

#### Scenario: Confirmed (`update_mode_auto_confirmed_prints_mode`)
- **WHEN** `agent-office update --mode auto` runs against a service in `notify` mode and the fake dialog answers Turn On
- **THEN** it prints `{"mode": "auto"}` and the mode is `auto`

#### Scenario: Declined (`update_mode_auto_declined_exits_3`)
- **WHEN** the fake dialog answers Cancel
- **THEN** it exits 3 with `not_confirmed` and the mode is unchanged

#### Scenario: Off and Notify need no dialog (`update_mode_notify_applies_without_dialog`)
- **WHEN** `agent-office update --mode off` and then `--mode notify` run
- **THEN** each mode is stored and no dialog is shown

#### Scenario: Channel first (`update_mode_with_channel_sets_channel_first`)
- **WHEN** `agent-office update --channel stable --mode notify` runs on the prerelease channel
- **THEN** the channel is stored as `stable`, then the mode

#### Scenario: Service stopped (`update_mode_with_service_stopped_exits_4`)
- **WHEN** `agent-office update --channel stable --mode auto` runs with no service
- **THEN** it exits 4, opens no database and stores nothing

#### Scenario: Not with check or to (`update_mode_with_check_or_to_exits_2`)
- **WHEN** `--mode` is given with `--check`, and again with `--to`
- **THEN** each exits 2 and asks the service for nothing

### Requirement: Turning On Automatic Installs Needs the Owner
Setting the mode to `auto` from another mode, through the agent route `POST /updates/mode` or the browser's settings route, SHALL show the native dialog that turns Unattended reopen on (same script, limits and one dialog at a time, with its own message) and store `auto` only on its Turn On; Cancel, giving up, a dialog already open or an error SHALL leave the mode unchanged. `off`, `notify`, and `auto` while already `auto`, SHALL apply with no dialog.

#### Scenario: Turn On stores auto (`agent_mode_route_auto_needs_turn_on`)
- **WHEN** `{mode: "auto"}` is posted to the mode route in `notify` mode and the fake dialog answers Turn On
- **THEN** the answer is `{mode: "auto", confirmed: true}`, the dialog got the update message as an argv item, and one `UpdateChanged` is sent

#### Scenario: Declined keeps the mode (`agent_mode_route_auto_declined_keeps_mode`)
- **WHEN** the fake dialog answers Cancel
- **THEN** the answer is `{mode: "notify", confirmed: false, dialog_open: false}` and no `UpdateChanged` is sent

#### Scenario: No dialog off the auto path (`agent_mode_route_sets_off_and_notify_without_dialog`, `agent_mode_route_auto_when_auto_shows_no_dialog`)
- **WHEN** the mode route sets `off`, then `notify`, and later `auto` while already `auto`
- **THEN** no dialog is shown, and each real change sends one `UpdateChanged`

#### Scenario: Another dialog open (`agent_mode_route_reports_dialog_open`)
- **WHEN** a second `{mode: "auto"}` arrives while the first one's dialog is on screen
- **THEN** it gets `{mode: "notify", confirmed: false, dialog_open: true}` and no second dialog is shown

#### Scenario: Dropped request (`mode_request_dropped_during_dialog_changes_nothing`)
- **WHEN** the client of a `{mode: "auto"}` request goes away while its dialog is open, and the owner then presses Turn On
- **THEN** the mode stays as it was and no `UpdateChanged` is sent

#### Scenario: Bad body (`agent_mode_route_rejects_bad_body`)
- **WHEN** the mode route gets `{mode: "sometimes"}`, then `{mode: "auto", channel: "stable"}`
- **THEN** both get 422 `invalid_data`, nothing changes and no dialog is shown

#### Scenario: One dialog across both uses (`one_dialog_open_across_both_uses`, `confirm_passes_its_message_as_argv`)
- **WHEN** the unattended dialog is open and an update confirm is asked for, and separately an update confirm runs alone
- **THEN** the first declines at once without a second dialog, and the second passes the update message only as argv after `--`

### Requirement: Update Error Codes
Installer errors SHALL use the `{code, detail}` shape: `run_open`, `update_running`, `nothing_to_install` 409, exit 3; `invalid_data`, `bad_signature`, `bad_response`, `checksum_mismatch`, `bad_archive`, `signature_mismatch`, `wrong_version`, `preflight_failed` 422, exit 3; `fetch_failed`, `download_failed`, `swap_failed` 500, exit 1; the CLI's own `restart_timeout` exit 4 and `not_confirmed` exit 3. Store errors inside an install SHALL keep their own code and status.

#### Scenario: Fixed mapping (`update_error_codes_map_to_status_and_exit`)
- **WHEN** each update error is mapped
- **THEN** its code, HTTP status and exit code match the list

### Requirement: Service PATH
The service's LaunchAgent SHALL carry the `PATH` that `service install` ran with, so the service finds the agent host's program. When the installed service starts and the plist on disk differs from what it would write, the service SHALL report `plist_outdated` in `GET /api/updates` and `agent-office update --check` until it matches.

#### Scenario: PATH in the plist (`plist_carries_install_path`)
- **WHEN** `service install` runs with `PATH=/opt/tools/bin:/usr/bin`
- **THEN** the plist's `EnvironmentVariables` holds that `PATH`

#### Scenario: Outdated plist (`service_flags_outdated_plist`)
- **WHEN** the plist on disk lacks `PATH` or differs from what the build would write
- **THEN** the comparison reports it outdated, and a later check doesn't clear `plist_outdated`

### Requirement: Update Test Hooks
`UpdateConfig` SHALL read the timings `AGENT_OFFICE_UPDATE_FIRST_CHECK_MS`, `_CHECK_MS`, `_RELOOK_MS`, `_FETCH_MS` and `_DOWNLOAD_MS`, and `AGENT_OFFICE_TEST_FEED_URL`, `AGENT_OFFICE_TEST_UPDATE_PUBKEY`, `AGENT_OFFICE_TEST_CODESIGN` and `AGENT_OFFICE_TEST_LAUNCHCTL` only with test hooks on, and nothing with them off. `AGENT_OFFICE_TEST_LAUNCHCTL` SHALL stand in for both `launchctl` and `lsregister`; with test hooks on, the update code SHALL never run the real ones.

#### Scenario: Overrides need test hooks (`update_overrides_need_test_hooks`)
- **WHEN** the config is built from variables that set `AGENT_OFFICE_UPDATE_CHECK_MS=1` and `AGENT_OFFICE_TEST_FEED_URL`, with test hooks off
- **THEN** it has the 6-hour interval and the GitHub feed over HTTPS, while the same variables with test hooks on give 1 ms and the test feed

#### Scenario: One stand-in for launchctl and lsregister (`swap_uses_launchctl_stand_in`)
- **WHEN** a test service swaps in a release with `AGENT_OFFICE_TEST_LAUNCHCTL` set, and another with test hooks on and it unset
- **THEN** the first stand-in logged `lsregister -f <home>/AgentOfficeNotifier.app`, and the second swap stops with `swap_failed` before the binary is replaced, running neither real tool

### Requirement: Test Feed and Key
`AGENT_OFFICE_TEST_FEED_URL` SHALL replace the `https://github.com/<repo>/releases/download/` prefix in each fetched URL only after the manifest rules pass against the real prefix, and SHALL allow plain HTTP with no proxy. `AGENT_OFFICE_TEST_UPDATE_PUBKEY` SHALL name a public key accepted beside the built-in ones. A release build SHALL trust only the keys in `macos/signing/update-keys.pub`, over HTTPS.

#### Scenario: Test key needs test hooks (`test_key_needs_test_hooks`)
- **WHEN** a manifest signed with the test key is checked with `AGENT_OFFICE_TEST_UPDATE_PUBKEY` set, first with test hooks off and then on
- **THEN** the first records `bad_signature` and the second verifies

#### Scenario: Release keys exclude the test key (`release_keys_exclude_test_key`)
- **WHEN** the built-in keys are listed
- **THEN** none has the test key's key id

#### Scenario: Committed fixtures current (`feed_fixtures_verify_with_test_key`)
- **WHEN** the committed feed fixtures are checked with the test key
- **THEN** `available` and `bad` verify, `bad-signature` doesn't, and `available`'s `sha256` and `size` match its archive

### Requirement: Test Hooks Fail Closed
With test hooks on, nothing real SHALL be reached: with `AGENT_OFFICE_TEST_FEED_URL` unset a check or install SHALL make no request and record `fetch_failed` ("no test feed"); with `AGENT_OFFICE_TEST_CODESIGN` unset the signature check SHALL fail (`signature_mismatch`) without running `codesign`; with `AGENT_OFFICE_OSASCRIPT` unset any confirm dialog SHALL decline without starting a program. A debug build without hooks SHALL make no request, recording `fetch_failed` ("no feed in debug builds").

#### Scenario: No test feed (`test_hooks_without_feed_make_no_request`)
- **WHEN** a check runs with test hooks on and `AGENT_OFFICE_TEST_FEED_URL` unset
- **THEN** the fake `Http` gets no call and `last_error` is `fetch_failed` with the detail "no test feed"

#### Scenario: Debug build without test hooks (`debug_build_without_hooks_makes_no_request`)
- **WHEN** a debug build checks with test hooks off
- **THEN** the fake `Http` gets no call and `last_error` is `fetch_failed` with the detail "no feed in debug builds"

#### Scenario: No codesign stand-in (`test_hooks_without_codesign_never_run_it`)
- **WHEN** an install verifies with test hooks on and `AGENT_OFFICE_TEST_CODESIGN` unset
- **THEN** it stops with `signature_mismatch` and no program was run

#### Scenario: No dialog stand-in (`test_hooks_without_osascript_decline`)
- **WHEN** test hooks are on, `AGENT_OFFICE_OSASCRIPT` is unset, and a confirm dialog is asked for
- **THEN** it declines and no program is started
