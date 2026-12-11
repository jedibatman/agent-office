## ADDED Requirements

### Requirement: Updates in Settings
Settings SHALL have an Updates section showing the running version (marked as a development build when it is one), a Stable or Prerelease channel switch, an Off, Notify or Install Automatically choice, when it last checked or the last error, and Check Now. When an update is available it SHALL name the version, link its release, and offer Install Now; while installing it SHALL say so and mark its buttons `aria-disabled`, keeping focus where it is. It SHALL follow `update_changed` live.

#### Scenario: Available update (`settings_shows_available_update`)
- **WHEN** Settings opens on a dev build while the test feed's signed manifest names `0.1.1-pre.2`
- **THEN** it shows the running version marked as a development build, "0.1.1-pre.2 is available", a release link and Install Now

#### Scenario: Change mode (`settings_changes_update_mode`)
- **WHEN** you pick Install Automatically
- **THEN** the service's mode is `auto` and every open tab shows it without reloading

#### Scenario: Check error (`settings_shows_check_error`)
- **WHEN** the test feed serves validly signed bytes that aren't JSON and you press Check Now
- **THEN** the section shows the `bad_response` error in place of the last-checked time

#### Scenario: Installing (`install_now_disables_buttons`)
- **WHEN** you press Install Now and the test feed takes a few seconds to fail the download
- **THEN** the section shows "Installing 0.1.1-pre.2…" with its buttons `aria-disabled` and focus still on Install Now, and enables them again once the install stops

#### Scenario: Live reload of updates (`use_updates_reloads_on_update_changed`)
- **WHEN** `useUpdates` sees `update_changed` and then `setting_changed`
- **THEN** it reads `/api/updates` again once, for the first only

### Requirement: Last Install Line
Settings › Updates SHALL always show a Last Install line, "none yet" or the relative time and the outcome of `last_install` in plain words, in a polite status region that always takes its space and never moves focus or scrolls the view; no toast. A failed download check SHALL say which check failed, that the version wasn't installed, and when it will be tried again.

#### Scenario: Last install shown in place (`settings_shows_last_install`)
- **WHEN** Install Now fails the code signature check under a fake `codesign` while focus is on the release link
- **THEN** the line reads that `0.1.1-pre.2` failed its download checks and wasn't installed, and focus and the scroll position are unchanged

### Requirement: Update Notice
When an update is available and the mode isn't Off, the header SHALL show a link naming the version that opens `/settings/updates`. It SHALL appear without moving focus or scrolling the view.

#### Scenario: Notice appears in place (`update_notice_never_moves_focus`)
- **WHEN** a check finds an update while focus is in a page's message box
- **THEN** the header shows the notice and focus and scroll are unchanged

### Requirement: Updates Accessibility Check
Besides the screens in "Accessibility Check", the end-to-end suite SHALL check the Settings view with its Updates section showing an available update and a Last Install line, and the header's update notice, with axe in light and in dark, and fail on any finding of serious or critical impact. The Updates controls SHALL be reachable and usable from the keyboard with a visible focus mark.

#### Scenario: Axe on updates (`a11y_no_serious_violations_light_and_dark`)
- **WHEN** Settings with an available update and a Last Install line, and the header notice, are checked in light and in dark
- **THEN** axe reports no serious or critical violations

## MODIFIED Requirements

### Requirement: Settings View
The UI SHALL have a Settings view at `/settings`, linked from the header, with the unattended switch. Turning it on SHALL show "Confirm in the dialog on your Mac" until the reply, then the result; turning it off SHALL need no confirm. It SHALL also hold the Updates section, and `/settings/updates` SHALL show the same view scrolled to that section without moving focus.

#### Scenario: Turn on and off (`settings_view_turns_unattended_on_and_off`)
- **WHEN** you press Turn On with a fake dialog that confirms, then Turn Off
- **THEN** the view reads on, then off, and a second tab's Settings view follows live

#### Scenario: Declined (`settings_view_shows_not_turned_on`)
- **WHEN** you press Turn On with a fake dialog that cancels
- **THEN** the view reads "Not turned on" and the setting is off

#### Scenario: Updates route (`settings_updates_route_shows_updates`)
- **WHEN** you open `/settings/updates` in a short window
- **THEN** the Settings view shows with its Updates section in view and focus on the document body
