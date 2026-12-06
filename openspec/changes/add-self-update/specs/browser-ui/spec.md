## ADDED Requirements

### Requirement: Updates in Settings
Settings SHALL have an Updates section showing the running version (marked as a development build when it is one), a Stable or Prerelease channel switch, an Off, Notify or Install Automatically choice, when it last checked or the last error, and Check Now. When an update is available it SHALL name the version, link its release, and offer Install Now; while installing it SHALL say so and disable its buttons.

#### Scenario: Available update (`settings_shows_available_update`)
- **WHEN** Settings opens while `0.1.1-pre.2` is available over a running `0.1.1-pre.1`
- **THEN** it shows "Version 0.1.1-pre.1", the version available, a release link and Install Now

#### Scenario: Change mode (`settings_changes_update_mode`)
- **WHEN** you pick Install Automatically
- **THEN** the service's mode is `auto` and every open tab shows it without reloading

### Requirement: Update Notice
When an update is available and the mode isn't Off, the header SHALL show a link naming the version that opens Settings at Updates. It SHALL appear without moving focus or scrolling the view.

#### Scenario: Notice appears in place (`update_notice_never_moves_focus`)
- **WHEN** a check finds an update while focus is in a page's message box
- **THEN** the header shows the notice and focus and scroll are unchanged
