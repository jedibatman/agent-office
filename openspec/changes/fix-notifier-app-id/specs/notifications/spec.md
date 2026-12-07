## MODIFIED Requirements

### Requirement: Clicking Opens the Page
The helper app SHALL be a bundle with id `local.agent-office.notify`, signed ad hoc in a source build and with the project's certificate in a release, installed at `<home>/AgentOfficeNotifier.app`. A click on its notification SHALL run `agent-office open <page-id>` from `<bundle's parent>/bin/` when that file is executable, else from `<user home>/.local/bin/`, opening that page in the default browser.

#### Scenario: Click opens the page (manual check, task 10.2 case 7)
- **WHEN** a notification is clicked while the helper isn't running
- **THEN** the browser opens that page

#### Scenario: New app id (`notifier_bundle_id_is_notify`, `signing_requirements_pin_committed_certificate`)
- **WHEN** the helper's `Info.plist` and its signing requirement are read
- **THEN** both name `local.agent-office.notify`
