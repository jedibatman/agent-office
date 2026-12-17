## REMOVED Requirements

### Requirement: Settings View
**Reason**: The unattended switch moves to the status menu (owner, 12/11/2026); the view keeps a read-only line, specified in "Settings View Shows Unattended Read-Only".
**Migration**: Turn Unattended Reopen on or off from the Agent Office menu in the menu bar; the route is unchanged.

### Requirement: Turn On Waiting Modal
**Reason**: The browser no longer turns Unattended Reopen on, so nothing waits on the Mac dialog from it; the status menu shows "Confirm on your Mac…" instead (`status-menu`, "Pending Confirm in the Menu").
**Migration**: None; turn it on from the menu.

## ADDED Requirements

### Requirement: Settings View Shows Unattended Read-Only
The UI SHALL have a Settings view at `/settings`, linked from the header, showing the unattended setting read-only: "On since <date>" or "Off", then "Change it from the Agent Office menu in the menu bar.", with no switch. It SHALL follow the setting live.

#### Scenario: Read-only (`settings_view_shows_unattended_read_only`)
- **WHEN** Settings is opened with the setting off, and the setting is then turned on through the route with a fake dialog that confirms
- **THEN** the view reads "Off" with the menu bar hint and no switch, then "On since" a date, without a reload

#### Scenario: Rereads on refocus (`settings_view_rereads_on_refocus`)
- **WHEN** the setting changes while the tab is hidden and the tab is shown again
- **THEN** the view shows the new value
