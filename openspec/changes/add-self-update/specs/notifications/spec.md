## ADDED Requirements

### Requirement: Update Notifications
In `notify` mode, or `auto` on a dev build (which never installs on its own), the service SHALL post one notification per newly available version, titled "Update available", its body naming the version and saying to run `agent-office update`. After an automatic install it SHALL post "Agent Office updated" when it took, "Update held back" when its preflight failed, and "Update didn't take" when its swap failed or didn't take; an asked install, none. A click on any of them SHALL open nothing.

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
- **WHEN** the service starts with no `update-state.json`, or one from an install that wasn't automatic
- **THEN** no update notice is posted

#### Scenario: Update notice opens nothing (`notifier_handles_post_update_verb`; manual check, task 11.3)
- **WHEN** the helper's source is read, and an update notification is clicked live
- **THEN** the source accepts `post-update <title> <body>` and gives that notification no page, and the click opens nothing

## MODIFIED Requirements

### Requirement: Notifications Run the Helper Without a Shell
The service SHALL post through the installed helper's executable with argv `post <page-id> <title>`, never through a shell, and SHALL log only the page id. With no helper installed it SHALL log one warning and post nothing. An update notice SHALL use argv `post-update <title> <body>` the same way and log only its kind and version.

#### Scenario: Title with shell text (`notification_title_passed_as_one_argument`)
- **WHEN** a page titled `x"; touch pwned; "` enters Waiting on You with a recording fake helper
- **THEN** the helper receives exactly the three arguments `post`, the page id and the title, and no file named `pwned` exists

#### Scenario: Update notice arguments (`update_notification_passed_as_arguments`)
- **WHEN** a check in `notify` mode finds `0.1.1-pre.2` with a recording fake helper
- **THEN** the helper receives exactly the three arguments `post-update`, `Update available` and `Agent Office 0.1.1-pre.2 is out. Run agent-office update to install it.`

#### Scenario: No helper (`missing_notifier_posts_nothing_and_warns_once`)
- **WHEN** two pages enter Waiting on You and no helper is installed
- **THEN** nothing is posted and the log has one warning
