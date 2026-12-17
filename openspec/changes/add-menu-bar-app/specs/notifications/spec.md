## ADDED Requirements

### Requirement: Update Notices
In `notify` mode, or `auto` on a dev build, the service SHALL post one "Update available" per new version, saying to run `agent-office update`. After an automatic install it SHALL post "Agent Office updated" when it took, "Update held back" when its preflight failed, and "Update didn't take" when its swap failed or didn't take; an asked install, none, unless it was put back; none with `start_failed` set (`self-update` posts "Update couldn't start"). A click on any SHALL open the status menu.

#### Scenario: Once per version (`update_notification_once_per_version`)
- **WHEN** two checks in a row find the same available version in `notify` mode
- **THEN** one notification is posted

#### Scenario: After automatic install (`auto_install_notifies_after_restart`)
- **WHEN** the service starts with `update-state.json` naming its own version from an automatic install
- **THEN** one "Agent Office updated" notification names the version

#### Scenario: Preflight failure in auto mode (`failed_preflight_notifies_in_auto_mode`)
- **WHEN** an automatic install stops with `preflight_failed`
- **THEN** one "Update held back" notification names the version

#### Scenario: Swap didn't take (`auto_swap_failed_sets_aside_and_notifies`, `auto_not_applied_sets_aside_and_notifies`)
- **WHEN** an automatic install stops with `swap_failed`, or the start after one records `not_applied`
- **THEN** one "Update didn't take" notification names the version and the running version and says to run `agent-office update --to <version>`

#### Scenario: Manual installs post nothing at start (`after_restart_notices_only_automatic_installs`)
- **WHEN** the service starts with no `update-state.json`, or one from an install that wasn't automatic and wasn't put back
- **THEN** no update notice is posted

#### Scenario: Update notice opens the menu (`notifier_handles_post_update_verb`, `testNotificationClickRouting`; manual check, Hands-On Check 7)
- **WHEN** the helper's source is read, the click router is tested, and an update notification is clicked live
- **THEN** the source accepts `post-update <title> <body>` and gives that notification no page, and the click opens the status menu

### Requirement: The Running Menu Takes Notification Clicks
While the helper runs as the status menu, it SHALL handle a click on the app's notifications: a page notification SHALL run `agent-office open -- <page-id>` as the short-lived helper does, and an update notification (no page) SHALL open the menu; the reopen macOS sends just after either click (within 1.5 s, or of the menu closing) SHALL open nothing. With no menu running, a click SHALL start Agent Office first (`mac-app`, "Opening the App").

#### Scenario: Click routing (`testNotificationClickRouting`)
- **WHEN** the click router gets the default action with a valid page id, with an invalid page id, with no page id, and a dismiss action
- **THEN** it returns open-page, nothing, show-menu and nothing

#### Scenario: Click reaches the running menu (manual check, task 1.1 and Hands-On Check 4)
- **WHEN** a page notification is clicked while the menu runs
- **THEN** the running menu opens the page, and no second helper process stays running

#### Scenario: A click's echo opens nothing (`testReopenRightAfterClickIsItsEcho`, `testEchoHeldWhileTheMenuWasOpenIsIgnored`, `testReopenLaterThanTheWindowOpensMenu`)
- **WHEN** a reopen arrives 20 ms after a notification click, or just after the menu that click opened closes, and another later
- **THEN** the echo opens nothing and the later one opens the menu

### Requirement: A Click Opens the Page From the App
A click on the app's page notification SHALL run `agent-office open -- <page-id>` with the `agent-office` beside the app's main executable (`Contents/MacOS/agent-office`) when that file is executable, else from `<user home>/.local/bin/`, opening that page in the default browser. With no menu running, a no-argument launch SHALL first start Agent Office (`mac-app`, "Opening the App").

#### Scenario: Click opens the page (manual check, Hands-On Check 4)
- **WHEN** a page notification is clicked while no menu runs
- **THEN** Agent Office is running and the browser opens that page

#### Scenario: CLI beside the executable (`testCliPathBesideExecutable`)
- **WHEN** the helper resolves the CLI from an app whose `Contents/MacOS/agent-office` is executable, and from one without it
- **THEN** it returns that file, and then `<user home>/.local/bin/agent-office`


## MODIFIED Requirements

### Requirement: Notifications Run the Helper Without a Shell
The service SHALL post through the installed app's main executable, and only when the service plist names its home, with argv `post <page-id> <title>`, never through a shell, and SHALL log only the page id. With no app installed, or a service on another home, it SHALL log one warning and post nothing. An update notice SHALL use argv `post-update <title> <body>` the same way and log only its kind and version.

#### Scenario: Title with shell text (`notification_title_passed_as_one_argument`)
- **WHEN** a page titled `x"; touch pwned; "` enters Waiting on You with a recording fake helper
- **THEN** the helper receives exactly the three arguments `post`, the page id and the title, and no file named `pwned` exists

#### Scenario: Update notice arguments (`update_notification_passed_as_arguments`)
- **WHEN** a check in `notify` mode finds `0.1.1-pre.2` with a recording fake helper
- **THEN** the helper receives exactly the three arguments `post-update`, `Update available` and `Agent Office 0.1.1-pre.2 is out. Run agent-office update to install it.`

#### Scenario: No helper (`missing_notifier_posts_nothing_and_warns_once`)
- **WHEN** two pages enter Waiting on You and no helper is installed
- **THEN** nothing is posted and the log has one warning

#### Scenario: Only the installed service's home (`installed_app_notifies_only_for_the_installed_home`)
- **WHEN** the app is installed and the service plist names another home, or no plist exists
- **THEN** a service on this home posts nothing; when the plist names this home it posts through the app's main executable


## REMOVED Requirements

### Requirement: Clicking Opens the Page
**Reason**: The helper is no longer a bundle in the home with the CLI in `<bundle's parent>/bin/`; it is the app's main executable.
**Migration**: "A Click Opens the Page From the App" here, and `mac-app`: "One App Holds Agent Office" for the bundle id and signing.

### Requirement: Update Notifications
**Reason**: A click on an update notice now opens the status menu instead of nothing.
**Migration**: "Update Notices" here keeps every other rule and scenario.
