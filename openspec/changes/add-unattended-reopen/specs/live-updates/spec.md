# Spec Delta: Live Updates

## ADDED Requirements

### Requirement: Run and Setting Events
Besides the events in "Change Events After Commit", the service SHALL send `RunChanged {session, run, open}` when a run opens and when it closes, and `SettingChanged {unattended}` when the unattended setting changes, each only after its transaction commits.

#### Scenario: Runs and the setting (`run_and_setting_changes_emit_events`)
- **WHEN** a run is opened and closed, and the setting is turned on
- **THEN** subscribers receive `RunChanged {open: true}`, `RunChanged {open: false}` and `SettingChanged {unattended: true}`, each after its commit
