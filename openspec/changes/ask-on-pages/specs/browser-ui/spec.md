## ADDED Requirements

### Requirement: Settings View Shows the Question Setting Read-Only
The Settings view SHALL show Keep Questions on Pages above Unattended reopen, read-only: "On" or "Off", what it does, and "Change it from the Agent Office menu in the menu bar.", with no switch. It SHALL follow the setting live.

#### Scenario: Read-only (`settings_view_shows_question_setting_read_only`)
- **WHEN** Settings is open with the setting off and it is then turned on through the route
- **THEN** the card reads "Off" with the menu bar hint and no switch, then "On", without a reload
