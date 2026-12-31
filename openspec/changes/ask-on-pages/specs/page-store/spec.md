## ADDED Requirements

### Requirement: Keep Questions on Pages Setting
The store SHALL keep one on or off setting, Keep Questions on Pages, off until the owner turns it on. Setting it to the state it is in SHALL change nothing and send no event.

#### Scenario: Off, on, on again (`ask_on_pages_setting_starts_off_and_changes_once`)
- **WHEN** a new database is opened and the setting is turned on twice
- **THEN** it reads off, then on, and one event is sent

#### Scenario: An existing database (`migration_adds_settings_table`)
- **WHEN** a database at the version before is opened, then opened again
- **THEN** the setting reads off, Unattended Reopen keeps its value, and the second open changes nothing
