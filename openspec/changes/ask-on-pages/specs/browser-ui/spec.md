## ADDED Requirements

### Requirement: Settings View Shows the Question Setting Read-Only
The Settings view SHALL show Keep Questions on Pages above Unattended reopen, read-only: "On" or "Off", what it does, and "Change it from the Agent Office menu in the menu bar.", with no switch. It SHALL follow the setting live, and leave the card out when the service doesn't name the setting.

#### Scenario: Read-only (`settings_view_shows_question_setting_read_only`)
- **WHEN** Settings is open with the setting off and it is then turned on through the route
- **THEN** the card reads "Off" with the menu bar hint and no switch, then "On", without a reload

#### Scenario: An older service (`settings_view_leaves_out_an_unknown_setting`)
- **WHEN** `GET /api/settings` answers with only `unattended`
- **THEN** the Unattended reopen card shows and this one doesn't
