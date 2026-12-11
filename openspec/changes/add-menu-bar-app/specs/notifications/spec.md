## ADDED Requirements

### Requirement: The Running Menu Takes Notification Clicks
While the helper runs as the status menu, it SHALL handle a click on the app's notifications: a page notification SHALL run `agent-office open <page-id>` as the short-lived helper does, and an update notification (no page) SHALL open the menu. With no menu running, a click SHALL start Agent Office first (`mac-app`, "Opening the App").

#### Scenario: Click routing (`testNotificationClickRouting`)
- **WHEN** the click router gets the default action with a valid page id, with an invalid page id, with no page id, and a dismiss action
- **THEN** it returns open-page, nothing, show-menu and nothing

#### Scenario: Click reaches the running menu (manual check, task 1.1 and Hands-On Check 4)
- **WHEN** a page notification is clicked while the menu runs
- **THEN** the running menu opens the page, and no second helper process stays running

### Requirement: A Click Opens the Page From the App
A click on the app's page notification SHALL run `agent-office open <page-id>` with the `agent-office` beside the app's main executable (`Contents/MacOS/agent-office`) when that file is executable, else from `<user home>/.local/bin/`, opening that page in the default browser. With no menu running, a no-argument launch SHALL first start Agent Office (`mac-app`, "Opening the App").

#### Scenario: Click opens the page (manual check, Hands-On Check 4)
- **WHEN** a page notification is clicked while no menu runs
- **THEN** Agent Office is running and the browser opens that page

#### Scenario: CLI beside the executable (`testCliPathBesideExecutable`)
- **WHEN** the helper resolves the CLI from an app whose `Contents/MacOS/agent-office` is executable, and from one without it
- **THEN** it returns that file, and then `<user home>/.local/bin/agent-office`

## REMOVED Requirements

### Requirement: Clicking Opens the Page
**Reason**: The helper is no longer a bundle in the home with the CLI in `<bundle's parent>/bin/`; it is the app's main executable.
**Migration**: "A Click Opens the Page From the App" here, and `mac-app`: "One App Holds Agent Office" for the bundle id and signing.
