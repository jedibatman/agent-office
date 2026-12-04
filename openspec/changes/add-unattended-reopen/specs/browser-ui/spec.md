# Spec Delta: Browser UI

## ADDED Requirements

### Requirement: Settings View
The UI SHALL have a Settings view at `/settings`, linked from the header, with the unattended switch. Turning it on SHALL show "Confirm in the dialog on your Mac" until the reply, then the result; turning it off SHALL need no confirm.

#### Scenario: Turn on and off (`settings_view_turns_unattended_on_and_off`)
- **WHEN** you press Turn On with a fake dialog that confirms, then Turn Off
- **THEN** the view reads on, then off, and a second tab's Settings view follows live

#### Scenario: Declined (`settings_view_shows_not_turned_on`)
- **WHEN** you press Turn On with a fake dialog that cancels
- **THEN** the view reads "Not turned on" and the setting is off

### Requirement: Unattended Mark on the Page
A page whose current version requested unattended reopen SHALL show "Unattended reopen requested" in its header, with "(off in Settings)" linking to `/settings` while the setting is off.

#### Scenario: Mark and hint (`page_shows_unattended_mark_and_off_hint`)
- **WHEN** a requested page is opened with the setting off, then the setting is turned on in another tab
- **THEN** the mark shows with the hint, then without it, with no reload

### Requirement: Run Banner and Stop
While the page's owner session has an open run, the page SHALL show "Running unattended since <time>" and a Stop button. Stop SHALL ask for confirmation ("Stop this run? The answers it started with, and any still waiting for this session, are set aside.") and then show "Stopped. <n> answers set aside." ("answer" when <n> is 1). Once a Stop lands, that run's banner SHALL not show again, after a reload or in another tab too. The banner SHALL appear and disappear live.

#### Scenario: Stop from the page (`run_banner_stop_ends_run`)
- **WHEN** a fake `claude` run is open for the page's session and you press Stop, then Stop Run
- **THEN** the result line shows, the banner disappears, and the run's answers show as set aside
