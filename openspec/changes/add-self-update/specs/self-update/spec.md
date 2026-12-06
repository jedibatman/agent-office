## ADDED Requirements

### Requirement: Update Setting
The service SHALL keep an update mode (`off`, `notify` or `auto`, default `notify`) and a channel (`stable` or `prerelease`). Until the owner picks a channel, it SHALL read as `prerelease` for a prerelease or dev build and `stable` otherwise.

#### Scenario: Defaults (`update_setting_defaults_follow_build`)
- **WHEN** a new database is opened by a prerelease build
- **THEN** the mode is `notify` and the channel reads `prerelease`, not yet picked

### Requirement: Update Check
The service SHALL check GitHub's releases for the project through `gh`, 2 minutes after start, every 6 hours while the mode isn't `off`, and whenever asked. It SHALL never read, store or log the GitHub token. A failure SHALL record an error code and a one-line detail and keep what was last found.

#### Scenario: gh missing (`check_records_gh_missing`)
- **WHEN** `gh` is not on the service's `PATH`
- **THEN** the check records `gh_missing` and the last found release stays

#### Scenario: Timer off (`check_timer_stops_when_off`)
- **WHEN** the mode is `off`
- **THEN** no timed check runs, and Check Now still runs one

### Requirement: Choosing a Release
A check SHALL consider only published releases whose tag is `v` followed by semver and that carry this architecture's tarball, SHALL drop prereleases on the `stable` channel, and SHALL pick the highest version. An update SHALL be available only when that version is above the running version and not set aside by a failed preflight.

#### Scenario: Stable ignores prereleases (`choose_stable_skips_prereleases`)
- **WHEN** releases `v0.2.0-pre.4`, `v0.1.0` and a draft `v0.3.0` exist and the channel is `stable`
- **THEN** the pick is `0.1.0`

#### Scenario: Prerelease takes the highest (`choose_prerelease_takes_highest`)
- **WHEN** the same releases exist and the channel is `prerelease`
- **THEN** the pick is `0.2.0-pre.4`

#### Scenario: Dev build sees any release (`choose_offers_release_over_dev_build`)
- **WHEN** the running build is `0.0.0-dev+abc1234`
- **THEN** any picked release is available

### Requirement: Verified Before Install
Before anything is replaced, the installer SHALL check the tarball's checksum, refuse archive entries outside the release folder, check the binary and the notifier against the pinned code requirements, check that the new binary reports the expected version, and run the new binary's `service check` on a copy of the live database. Any failure SHALL stop the install with nothing replaced.

#### Scenario: Wrong signature (`install_refuses_unpinned_signature`)
- **WHEN** the downloaded binary is signed ad hoc
- **THEN** the install stops with `signature_mismatch` and the installed binary is unchanged

#### Scenario: Escaping path (`install_refuses_path_outside_release_folder`)
- **WHEN** the tarball lists an entry containing `..`
- **THEN** the install stops with `bad_archive` before extracting

#### Scenario: Clean retry (`install_retries_same_version_cleanly`)
- **WHEN** an install of a version stopped after downloading and is run again
- **THEN** it downloads into an emptied folder, makes fresh database copies, and succeeds

### Requirement: Failed Versions Held Back
A version whose `service check` failed SHALL be set aside, so no automatic install tries it again. A version that failed any other check SHALL be held back until the next timed check.

#### Scenario: Preflight fails (`install_sets_aside_failed_preflight`)
- **WHEN** the new binary's `service check` exits 1 on the database copy
- **THEN** nothing is replaced, the version is set aside, and later automatic installs skip it

#### Scenario: Other failure (`failed_verify_holds_until_next_check`)
- **WHEN** a version fails its signature check in `auto` mode
- **THEN** it isn't downloaded again until the next timed check

### Requirement: Swap and Restart
After the checks pass, the installer SHALL keep a copy of the database as a record (the newest 3 kept), replace the binary with a rename, replace the notifier, and restart the service on the new binary. The new service SHALL bring the plugin to its own version at start (rewriting `<home>/claude-plugin/` and asking Claude Code to refresh it when the plugin there carries another version), and SHALL record the install's outcome once. Nothing SHALL be rolled back.

#### Scenario: Start brings the plugin to the binary's version (`start_rewrites_plugin_when_version_differs`)
- **WHEN** the service starts and `<home>/claude-plugin/` holds a plugin of another version
- **THEN** the plugin is rewritten at the service's own version and Claude Code is asked to refresh it

#### Scenario: CLI install with the service stopped (`update_cli_installs_and_reports_new_version`)
- **WHEN** `agent-office update` installs an available release while the service isn't running
- **THEN** it runs the release's own `service install`, prints the new version, and a record copy of the database exists

#### Scenario: Service-side failure reaches the CLI (`update_cli_reports_service_verify_failure`)
- **WHEN** `agent-office update` asks the running service and the download fails its signature check
- **THEN** the CLI prints `signature_mismatch` and exits 3, and nothing is replaced

#### Scenario: CLI asks the running service (`update_cli_delegates_to_running_service`)
- **WHEN** `agent-office update` runs while the service is running
- **THEN** the service runs the install and exits with code 75, and the CLI waits for `/ping` to answer with the new version

#### Scenario: Outcome recorded once (`restart_records_outcome_once`)
- **WHEN** the new service starts with `update-state.json` naming its own version
- **THEN** it records success and removes the file, and a second start records nothing

### Requirement: Quiet Moments for Automatic Install
In `auto` mode the service SHALL install an available release only when the running build isn't a dev build, no unattended run is open, and no answer was made in the last 10 minutes, looking again every 5 minutes otherwise. Install Now and `agent-office update` SHALL refuse with `run_open` while an unattended run is open. Once an install has passed its gate, no unattended run SHALL start until it restarts the service or stops. A second install SHALL refuse with `update_running` while one runs.

#### Scenario: Waits for a run (`auto_install_waits_for_open_run`)
- **WHEN** an update is available in `auto` mode while an unattended run is open
- **THEN** nothing is installed until the run has ended and 10 minutes pass with no answer

#### Scenario: Held after the gate (`no_run_opens_after_gate`)
- **WHEN** an answer that would start an unattended run arrives after an install has passed its gate
- **THEN** no run starts before the restart, and if the install stops instead, the run can start

#### Scenario: Second installer (`second_installer_refuses_update_running`)
- **WHEN** an install is asked for while another holds the lock
- **THEN** it refuses with `update_running`

#### Scenario: Never over a dev build (`auto_install_skips_dev_build`)
- **WHEN** the running build is a dev build in `auto` mode
- **THEN** it notifies but never installs on its own

### Requirement: Update Command
`agent-office update` SHALL install the available release; `--check` SHALL only check and print `version`, `latest` and `available`; `--channel` SHALL pick the channel first; `--to <version>` SHALL install that release even when it was set aside, and SHALL refuse any version at or below the installed one. The CLI SHALL NOT change the update mode, which only the browser sets.

#### Scenario: Agents can't set the mode (`agent_settings_route_refuses_mode`)
- **WHEN** a request on the agent socket's `/update/settings` carries `mode`
- **THEN** it is refused and the mode is unchanged

#### Scenario: Check only (`update_check_prints_without_installing`)
- **WHEN** `agent-office update --check` runs with a newer release out
- **THEN** it prints `available: true` and installs nothing

### Requirement: Service PATH
The service's LaunchAgent SHALL carry the `PATH` that `service install` ran with, so the service finds `gh` and `claude`. When the plist on disk differs from what the running build would write, Settings SHALL say to run `agent-office service install` until it matches.

#### Scenario: PATH in the plist (`plist_carries_install_path`)
- **WHEN** `service install` runs with `PATH=/opt/tools/bin:/usr/bin`
- **THEN** the plist's `EnvironmentVariables` holds that `PATH`

#### Scenario: Outdated plist (`service_flags_outdated_plist`)
- **WHEN** the service starts and the plist on disk differs from what it would write
- **THEN** `/api/updates` reports `plistOutdated: true`, and a later check doesn't clear it
