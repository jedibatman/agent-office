## MODIFIED Requirements

### Requirement: Run and Setting Events
Besides the events in "Change Events After Commit", the service SHALL send `RunChanged {session, run, open}` when a run opens and when it closes, and `SettingChanged {unattended}` when the unattended setting changes, each only after its transaction commits. It SHALL also send `UpdateChanged` (no fields) when the update setting or update state changes, only after its transaction commits.

#### Scenario: Runs and the setting (`run_and_setting_changes_emit_events`)
- **WHEN** a run is opened and closed, and the setting is turned on
- **THEN** subscribers receive `RunChanged {open: true}`, `RunChanged {open: false}` and `SettingChanged {unattended: true}`, each after its commit

#### Scenario: Update changes (`update_changes_emit_events_after_commit`)
- **WHEN** the update mode changes, a check records a new release, and a write of the update state rolls back
- **THEN** subscribers receive one `UpdateChanged` for each of the first two, each after its commit, and none for the rollback
