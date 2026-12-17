## ADDED Requirements

### Requirement: Menu LaunchAgent Contents
`launchd::render_menu_plist` SHALL describe the job `local.agent-office.menu` running `~/Applications/Agent Office.app/Contents/MacOS/Agent Office menu` with `RunAtLoad`, `KeepAlive` `{SuccessfulExit: false}`, `ThrottleInterval` 10, `LimitLoadToSessionType` `Aqua`, `ProcessType` `Interactive`, `AGENT_OFFICE_HOME` set to the home, and stdout and stderr going to `menu.log` in the logs folder.

#### Scenario: Plist (`menu_plist_has_label_runatload_keepalive_on_failure_and_aqua`)
- **WHEN** `render_menu_plist` renders for a home and a logs folder
- **THEN** the plist parses, has label `local.agent-office.menu`, the two program arguments, `RunAtLoad` true, `KeepAlive` with only `SuccessfulExit` false, `ThrottleInterval` 10, `LimitLoadToSessionType` `Aqua`, `ProcessType` `Interactive`, the home in `AGENT_OFFICE_HOME`, and `menu.log` for both outputs

### Requirement: Menu LaunchAgent Install and Uninstall
`service install` SHALL write `~/Library/LaunchAgents/local.agent-office.menu.plist` after the service's plist, boot out a loaded menu job and bootstrap it; a failed menu bootstrap SHALL be a warning, not a failed install. `service uninstall` SHALL boot the menu job out and remove its plist before the service job (`mac-app`, "Uninstall Removes the App").

#### Scenario: Install (`install_writes_and_bootstraps_menu_job`)
- **WHEN** install runs into temp targets with a fake `Launchctl`
- **THEN** the menu plist is written and bootstrapped after the service's

#### Scenario: Bootstrap failure warns (`menu_bootstrap_failure_only_warns`)
- **WHEN** the fake fails the menu job's bootstrap
- **THEN** install succeeds with one warning and the service is running

#### Scenario: Uninstall (`uninstall_removes_menu_job_first`)
- **WHEN** uninstall runs with both jobs loaded
- **THEN** the menu job is booted out and its plist removed before the service job and the app

### Requirement: Installed Service Loads the Menu Job at Start
At every start, only when the running executable is the installed binary in its own home, the service SHALL, after the notifier starts, write the menu plist when it is missing or differs from `render_menu_plist`, and bootstrap the menu job when it isn't loaded; a loaded job SHALL be left alone, and nothing SHALL be written or loaded when the app's main executable is missing. Failures SHALL be logged as warnings with codes only and never stop the start.

#### Scenario: Missing plist (`ensure_menu_job_writes_missing_plist_and_bootstraps`)
- **WHEN** `ensure_menu_job` runs with no menu plist and the job not loaded
- **THEN** the plist is written and the job bootstrapped once

#### Scenario: Loaded job left alone (`ensure_menu_job_leaves_loaded_job_alone`)
- **WHEN** the plist matches and the job is loaded
- **THEN** nothing is written, booted out, bootstrapped or kickstarted

#### Scenario: Changed plist (`ensure_menu_job_rewrites_changed_plist`)
- **WHEN** the plist on disk differs and the job is loaded
- **THEN** the plist is rewritten and the loaded job is not restarted

#### Scenario: No app executable at start (`ensure_menu_job_skips_without_app_executable`)
- **WHEN** `ensure_menu_job` runs with no main executable in the installed app
- **THEN** it writes and bootstraps nothing and returns one warning

#### Scenario: Dev or test service (`dev_service_never_touches_menu_job`)
- **WHEN** a test service started from the build folder starts with the `launchctl` stand-in set
- **THEN** the stand-in's log records no call and no menu plist is written

## MODIFIED Requirements

### Requirement: Paths and Overrides
The home SHALL be `~/Library/Application Support/agent-office/` (mode 0700), overridden by `AGENT_OFFICE_HOME`, which SHALL be absolute (a relative value is refused with an error naming it); logs `~/Library/Logs/agent-office/`; the installed binary `~/Applications/Agent Office.app/Contents/MacOS/agent-office` (`mac-app`); the launchd label `local.agent-office`.

#### Scenario: Home override (`socket_and_home_permissions_are_owner_only`)
- **WHEN** `AGENT_OFFICE_HOME` is set
- **THEN** the service keeps its database, lock, socket, token and `service.json` under that folder, created with mode 0700

#### Scenario: Relative home (`relative_home_is_refused`, `relative_home_exits_2`)
- **WHEN** `AGENT_OFFICE_HOME` is a relative path
- **THEN** `service run` exits 1 and the agent commands exit 2, each naming `AGENT_OFFICE_HOME`, and nothing is created

### Requirement: Installer Tests Stay Off the Real System
Automated tests SHALL NOT call `launchctl` or `lsregister` and SHALL NOT write under the real `~/Library`, `~/Applications` or `~/.local/bin`; the plists SHALL be produced by pure render steps that tests call directly.

#### Scenario: Plist test is pure (`plist_has_label_runatload_keepalive_throttle_and_logs`)
- **WHEN** the launchd tests run
- **THEN** they check the rendered plist text without running `launchctl` or touching the real home folders

### Requirement: Foreground Run
`agent-office service run` SHALL run the service in the foreground. It SHALL exit 0 when stopped by SIGTERM or SIGINT, 75 when it stops to restart into an installed update or after putting the previous app back (see `self-update`), and 1 when it fails.

#### Scenario: Run in the foreground (`second_service_refuses_to_start`; every service test spawns `service run`)
- **WHEN** `service run` is started in a shell
- **THEN** the service runs until stopped, holding the lock

#### Scenario: Update restart exit code (`update_cli_delegates_to_running_service`)
- **WHEN** the service passes an install's gate and swaps in the new files
- **THEN** `service run` exits 75

## REMOVED Requirements

### Requirement: Launchd Install
**Reason**: The binary no longer lives at `<home>/bin/agent-office`; install places one app.
**Migration**: `mac-app`: "Install Places the App", "Install Links and Loads the Jobs", "Service LaunchAgent Runs the App's Binary" and "Install Moves an Older Layout".

### Requirement: Launchd Uninstall
**Reason**: Uninstall removes the app and both jobs.
**Migration**: `mac-app`: "Uninstall Removes the App".

### Requirement: Notifier Bundle Install
**Reason**: The notifier is the app's main executable, not a separate bundle in the home.
**Migration**: `mac-app`: "Install Places the App".

### Requirement: Notifier Registered With LaunchServices
**Reason**: The app is registered as a whole.
**Migration**: `mac-app`: "Install Places the App", "Install Moves an Older Layout" and "Uninstall Removes the App".
