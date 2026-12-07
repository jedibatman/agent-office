# notifications Specification

## Purpose

Tells the owner, with a native macOS notification, when a page starts waiting on them, and opens that page when the notification is clicked.

## Requirements

### Requirement: A Notification When a Page Starts Waiting
The service SHALL post one notification for each page that enters Waiting on You, titled `Waiting on you` with the page title cut to 120 characters as its body. Pages already waiting when the service starts SHALL NOT be notified. A page SHALL be notified again only after it has left Waiting on You and entered it again. Changes SHALL be coalesced over 500 ms.

#### Scenario: New question page (`notifies_once_when_page_enters_waiting`)
- **WHEN** an agent publishes an options page and then patches its state twice
- **THEN** exactly one notification is posted for it, with its title

#### Scenario: Waiting at start (`no_notification_for_pages_waiting_at_start`)
- **WHEN** the service starts with a page already waiting
- **THEN** no notification is posted for it

#### Scenario: Answered then republished (`notifies_again_after_page_leaves_and_reenters`)
- **WHEN** a person answers a waiting page and its agent then publishes a new version
- **THEN** a second notification is posted for it

#### Scenario: Long title (`notification_title_is_cut_to_120_chars`)
- **WHEN** a page with a 200-character title (the longest a page title can be) enters Waiting on You
- **THEN** the posted body is its first 120 characters

### Requirement: Notifications Run the Helper Without a Shell
The service SHALL post through the installed helper's executable with argv `post <page-id> <title>`, never through a shell, and SHALL log only the page id. With no helper installed it SHALL log one warning and post nothing.

#### Scenario: Title with shell text (`notification_title_passed_as_one_argument`)
- **WHEN** a page titled `x"; touch pwned; "` enters Waiting on You with a recording fake helper
- **THEN** the helper receives exactly the three arguments `post`, the page id and the title, and no file named `pwned` exists

#### Scenario: No helper (`missing_notifier_posts_nothing_and_warns_once`)
- **WHEN** two pages enter Waiting on You and no helper is installed
- **THEN** nothing is posted and the log has one warning

### Requirement: Clicking Opens the Page
The helper app SHALL be a bundle with id `local.agent-office.notify`, signed ad hoc in a source build and with the project's certificate in a release, installed at `<home>/AgentOfficeNotifier.app`. A click on its notification SHALL run `agent-office open <page-id>` from `<bundle's parent>/bin/` when that file is executable, else from `<user home>/.local/bin/`, opening that page in the default browser.

#### Scenario: Click opens the page (manual check, task 10.2 case 7)
- **WHEN** a notification is clicked while the helper isn't running
- **THEN** the browser opens that page

#### Scenario: New app id (`notifier_bundle_id_is_notify`, `signing_requirements_pin_committed_certificate`)
- **WHEN** the helper's `Info.plist` and its signing requirement are read
- **THEN** both name `local.agent-office.notify`

### Requirement: Helper Carries the App Icon
The notifier helper's build SHALL copy `macos/notifier/AppIcon.icns` into the bundle's `Contents/Resources/` before signing, and its `Info.plist` SHALL name it with `CFBundleIconFile`, so notifications and System Settings show the app icon.

#### Scenario: Bundle has the icon (`notifier_plist_names_app_icon_and_icns_exists`)
- **WHEN** the plist and the icon file in `macos/notifier/` are checked
- **THEN** the plist names `AppIcon` and `AppIcon.icns` is an `icns` file
