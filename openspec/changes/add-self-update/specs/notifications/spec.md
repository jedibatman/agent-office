## ADDED Requirements

### Requirement: Update Notifications
In `notify` mode, or in `auto` mode on a dev build (which never installs on its own), the service SHALL post one notification per newly available version, titled "Update available" with "Agent Office <version>" as its body. In `auto` mode it SHALL post "Agent Office updated" with the version after an automatic install succeeds, and "Update held back" with "<version> failed its check" when a version fails its preflight. Clicking any of them SHALL open Settings at Updates.

#### Scenario: Once per version (`update_notification_once_per_version`)
- **WHEN** two checks in a row find the same available version in `notify` mode
- **THEN** one notification is posted

#### Scenario: After automatic install (`auto_install_notifies_after_restart`)
- **WHEN** the service starts with `update-state.json` naming its own version from an automatic install
- **THEN** one "Agent Office updated" notification names the version

#### Scenario: Preflight failure in auto mode (`failed_preflight_notifies_in_auto_mode`)
- **WHEN** an automatic install stops with `preflight_failed`
- **THEN** one "Update held back" notification names the version

## MODIFIED Requirements

### Requirement: Notifications Run the Helper Without a Shell
The service SHALL post through the installed helper's executable with argv `post <page-id> <title>`, never through a shell, and SHALL log only the page id. With no helper installed it SHALL log one warning and post nothing. An update notice SHALL use argv `post-update <title> <body>` the same way and log only its kind and version.

#### Scenario: Title with shell text (`notification_title_passed_as_one_argument`)
- **WHEN** a page titled `x"; touch pwned; "` enters Waiting on You with a recording fake helper
- **THEN** the helper receives exactly the three arguments `post`, the page id and the title, and no file named `pwned` exists

#### Scenario: Update notice arguments (`update_notification_passed_as_arguments`)
- **WHEN** a check in `notify` mode finds `0.1.1-pre.2` with a recording fake helper
- **THEN** the helper receives exactly the three arguments `post-update`, `Update available` and `Agent Office 0.1.1-pre.2`

#### Scenario: No helper (`missing_notifier_posts_nothing_and_warns_once`)
- **WHEN** two pages enter Waiting on You and no helper is installed
- **THEN** nothing is posted and the log has one warning

### Requirement: Clicking Opens the Page
The helper app SHALL be a bundle with id `local.agent-office.notify`, signed ad hoc in a source build and with the project's certificate in a release, installed at `<home>/AgentOfficeNotifier.app`. A click on its notification SHALL run `agent-office open <page-id>` from `<bundle's parent>/bin/` when that file is executable, else from `<user home>/.local/bin/`, opening that page in the default browser. A click on an update notification SHALL run `agent-office open --updates` the same way.

#### Scenario: Click opens the page (manual check, task 10.2 case 7)
- **WHEN** a notification is clicked while the helper isn't running
- **THEN** the browser opens that page

#### Scenario: Update click target (`notifier_handles_post_update_verb`; manual check, task 11.3)
- **WHEN** the helper's source is read, and an update notification is clicked live
- **THEN** the source accepts `post-update <title> <body>` and runs `open --updates` for it, and the click opens Settings at Updates

#### Scenario: New app id (`notifier_bundle_id_is_notify`, `signing_requirements_pin_committed_certificate`)
- **WHEN** the helper's `Info.plist` and its signing requirement are read
- **THEN** both name `local.agent-office.notify`
