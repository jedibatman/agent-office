## MODIFIED Requirements

### Requirement: Menu LaunchAgent Install and Uninstall
`service install` SHALL write `~/Library/LaunchAgents/local.agent-office.menu.plist` after the service's plist, boot out a loaded menu job and bootstrap it; a failed menu bootstrap SHALL be a warning, not a failed install. `service uninstall` SHALL boot the menu job out and remove its plist before the service job (`mac-app`, "Uninstall Removes the App").

#### Scenario: Install (`install_writes_and_bootstraps_menu_job`)
- **WHEN** install runs into temp targets with a fake `Launchctl`
- **THEN** the menu plist is written and bootstrapped after the service's

#### Scenario: Bootstrap failure warns (`menu_bootstrap_failure_only_warns`)
- **WHEN** the fake fails the menu job's bootstrap
- **THEN** install succeeds with one warning and the service is running

#### Scenario: A menu the service loaded meanwhile (`install_counts_a_menu_the_service_loaded_meanwhile`)
- **WHEN** the menu job's bootstrap fails but the job is loaded, as when the restarted service loaded it first
- **THEN** install succeeds with no warning

#### Scenario: Uninstall (`uninstall_removes_menu_job_first`)
- **WHEN** uninstall runs with both jobs loaded
- **THEN** the menu job is booted out and its plist removed before the service job and the app
