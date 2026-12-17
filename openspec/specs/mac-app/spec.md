# mac-app Specification

## Purpose

Agent Office as one Mac app: its layout and signing, install from the app and the move from the older layout, uninstall, opening it, the self-update swap of the whole app, and the release that ships it.

## Requirements

### Requirement: One App Holds Agent Office
Agent Office SHALL be one bundle, `Agent Office.app`: id `local.agent-office.notify`, name "Agent Office", `LSUIElement` true, main executable `Contents/MacOS/Agent Office` (menu and notifier), and the service and CLI binary `Contents/MacOS/agent-office`. The binary SHALL be signed as `local.agent-office` before the bundle: ad hoc in a source build; in a release with the project's certificate, each satisfying its requirement in `macos/signing/`.

#### Scenario: Layout (acceptance check, `macos/notifier/check-app.sh`)
- **WHEN** `sh macos/notifier/build.sh` has built the app and the check script reads it
- **THEN** its `Info.plist` has the id, name, `LSUIElement` and executable above, and both executables are in `Contents/MacOS/`

#### Scenario: Id and pins (`notifier_bundle_id_is_notify`, `signing_requirements_pin_committed_certificate`)
- **WHEN** the app's `Info.plist` and the committed requirements are read
- **THEN** the plist and `notifier.req` name `local.agent-office.notify`, `agent-office.req` names `local.agent-office`, and both pin the committed certificate

#### Scenario: Release signing (`release_satisfies_committed_requirements`)
- **WHEN** the release workflow's smoke test runs `codesign --verify --strict` with the committed requirements
- **THEN** the bundle passes `notifier.req` and its `agent-office` passes `agent-office.req`

### Requirement: The App Lives in the User's Applications Folder
The installed app SHALL be `~/Applications/Agent Office.app` (the folder made when missing). `<home>` SHALL hold no installed binary or app; its only app copies are under `<home>/updates/` (`self-update`). The installed binary SHALL be `~/Applications/Agent Office.app/Contents/MacOS/agent-office`, canonicalised, for every rule that asks whether the running executable is the installed one, and its `--version` SHALL be the installed version.

#### Scenario: Installed binary (`installed_binary_is_inside_the_app`)
- **WHEN** `Targets` is built for test folders
- **THEN** `installed_binary()` is `<applications>/Agent Office.app/Contents/MacOS/agent-office` and no target lies under `<home>/bin`

### Requirement: Install Places the App
`service install` SHALL install the app holding the running binary, found from its canonical path (so a run through the `~/.local/bin` link finds the installed app). When that app isn't the installed one, it SHALL copy it to a temp name in `~/Applications`, swap it into place in one rename, and remove the old copy and any leftover temp copies. It SHALL then register the app with LaunchServices; a failure there is a warning.

#### Scenario: Copied into place (`install_copies_app_into_applications`)
- **WHEN** install runs from an app in a temp release folder with a fake `Launchctl`
- **THEN** the installed app has the release's files, no temp copy is left, and it was registered before the service was bootstrapped

#### Scenario: Already in place (`install_in_place_copies_nothing`, `install_via_link_uses_installed_app`)
- **WHEN** install runs from the installed app's own binary, and again through the `~/.local/bin` link to it
- **THEN** nothing is copied either time, and the plists, link and jobs are written and loaded as usual

#### Scenario: Not inside an app (`install_from_bare_binary_exits_1`)
- **WHEN** install runs from a binary that isn't in `Contents/MacOS/` of an app
- **THEN** it exits 1 naming `macos/notifier/build.sh`, and nothing is written

#### Scenario: Install twice (manual check, Hands-On Check 1)
- **WHEN** `service install` runs a second time
- **THEN** it succeeds and leaves one running service and one menu

### Requirement: Install Replaces Only Agent Office
When `~/Applications/Agent Office.app` holds an app whose `Info.plist` doesn't name `local.agent-office.notify`, `service install` SHALL refuse with exit 1 before writing anything.

#### Scenario: Another app at the path (`install_refuses_an_app_that_is_not_ours`)
- **WHEN** `~/Applications/Agent Office.app` holds an app with another id and install runs
- **THEN** it exits 1 and writes nothing: no plist, no link, and the other app is unchanged

### Requirement: Install Links and Loads the Jobs
After placing the app, install SHALL point `~/.local/bin/agent-office` at the installed binary (warning when `~/.local/bin` isn't on `PATH`), write both plists, boot out each job (errors ignored) and bootstrap it in `gui/<uid>`. It SHALL warn, naming the fix, when the installed app carries the quarantine attribute.

#### Scenario: Link and jobs (`install_links_and_loads_both_jobs`, `install_warns_when_local_bin_is_not_on_path`)
- **WHEN** install runs on test folders with a fake `Launchctl`, and again with `~/.local/bin` missing from `PATH`
- **THEN** the link points at the installed binary, each job was booted out then bootstrapped, and the second run warns once about `PATH`

#### Scenario: Quarantined copy (`install_warns_on_quarantined_app`)
- **WHEN** install runs from an app whose folder has `com.apple.quarantine` set
- **THEN** it installs as usual and prints one warning naming the attribute

### Requirement: Service LaunchAgent Runs the App's Binary
The service plist SHALL run `[<installed binary>, service, run]` with `RunAtLoad`, `KeepAlive`, `ThrottleInterval` 10, `AGENT_OFFICE_HOME` and the rest of its environment as before, and both outputs in the logs folder. It and the menu's plist SHALL carry `AssociatedBundleIdentifiers` `[local.agent-office.notify]`.

#### Scenario: Plist contents (`plist_has_label_runatload_keepalive_throttle_and_logs`)
- **WHEN** the plist is rendered for test folders
- **THEN** it has label `local.agent-office`, the installed binary with `service run`, `RunAtLoad`, `KeepAlive`, `ThrottleInterval` 10, `AGENT_OFFICE_HOME`, both log paths and the associated bundle id

### Requirement: Install Moves an Older Layout
When `<home>/bin/agent-office` or `<home>/AgentOfficeNotifier.app` exists, install SHALL, after the app is in place and before loading the jobs, ask LaunchServices to forget the old bundle, remove both and their temp copies, and replace `~/.local/bin/agent-office` when it points at the old binary. This step SHALL never remove anything else in the home.

#### Scenario: Older layout moved (`install_moves_legacy_layout`)
- **WHEN** install runs on a home with the older layout, our link to it, and a database
- **THEN** the old bundle was unregistered, `<home>/bin` and the old bundle are gone, the link points into the app, and the database is still there

#### Scenario: Someone else's link (`install_keeps_foreign_link`)
- **WHEN** `~/.local/bin/agent-office` points somewhere that is neither the older binary nor the app's
- **THEN** install leaves it and warns once

### Requirement: Uninstall Removes the App
`service uninstall` SHALL boot out the menu job and then the service job, remove both plists, the link only if it points into the app or at the older binary, ask LaunchServices to forget the app, then remove the app, its temp copies, any older layout and the plugin work folders. It SHALL refuse, with nothing run or removed, when the service plist names another home, and SHALL leave an app that isn't Agent Office in place. It SHALL never delete the database or anything else that isn't its own.

#### Scenario: Uninstall keeps your data (`uninstall_removes_app_and_keeps_data`)
- **WHEN** uninstall runs on test folders with both jobs loaded, the app, our link and a database
- **THEN** the jobs were booted out menu first, the app was unregistered before removal, the plists, link and app are gone, and the database is still there

#### Scenario: Someone else's link (`uninstall_leaves_a_link_that_points_elsewhere`)
- **WHEN** `~/.local/bin/agent-office` points somewhere else
- **THEN** uninstall leaves it in place

#### Scenario: Another home's service (`uninstall_refuses_another_homes_service`)
- **WHEN** the service plist names another home and uninstall runs
- **THEN** it exits 1, runs no `launchctl` and removes nothing

#### Scenario: Not our app (`uninstall_leaves_an_app_that_is_not_ours`)
- **WHEN** the app path holds an app with another id
- **THEN** uninstall leaves it in place and reports it as left alone

### Requirement: Opening the App
A launch with no arguments SHALL run `agent-office service start`, then open the clicked page, or ask the menu to open itself (the distributed notification `local.agent-office.menu.show`, sent once the menu is ready), and exit 0; a failed start SHALL show an alert and exit 1. A running menu SHALL post `local.agent-office.menu.ready` once it knows the service's state (at most 3 s after drawing its item), and open on `menu.show` and on a reopen, starting the service first when Not Running.

#### Scenario: Launch routing (`testNoArgLaunchRouting`)
- **WHEN** the launch router gets a default launch, a page click, an update click, and a failed start
- **THEN** it returns start-and-show, start-and-open-page, start-and-show, and alert-and-exit-1

#### Scenario: Open from Spotlight (manual check, task 1.1 and Hands-On Check 5)
- **WHEN** Agent Office is opened from Spotlight after Quit, and again while it runs
- **THEN** the first starts the service and the menu, the second opens the menu, and no extra process stays running

### Requirement: Release Holds the App
A release SHALL hold `agent-office-<version>-aarch64-apple-darwin.tar.gz`, holding `agent-office-<version>/Agent Office.app` beside the licence and notices, and its `.sha256` file. The app's `agent-office` SHALL embed the web UI and the plugin. Running `Agent Office.app/Contents/MacOS/agent-office service install` from the unpacked tarball SHALL install exactly as a source build's install does.

#### Scenario: Install from the tarball (`install_from_release_layout`)
- **WHEN** install runs from an unpacked release in temp folders
- **THEN** the app, both plists, the link and the plugin are installed and the service starts
