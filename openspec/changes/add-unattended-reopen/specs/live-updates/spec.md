# Spec Delta: Live Updates

## MODIFIED Requirements

### Requirement: Change Events After Commit
After each committed change the service SHALL send an event: `PageChanged {page, version, revision, session}`, `AnswerChanged {answer, page, session, status}`, `PageDeleted {page, version, session}` (the page's last version and owner), `RunChanged {session, run, open}` (a run opened or closed) or `SettingChanged {unattended}`. Events SHALL be sent only after the commit, never after a rollback. Answers removed with a deleted page SHALL send no `AnswerChanged`.

#### Scenario: Publish sends PageChanged after commit (`publish_emits_page_changed_after_commit`)
- **WHEN** an agent publishes a page
- **THEN** subscribers receive `PageChanged` for it, and only after the change is committed

#### Scenario: Failed publish sends nothing (`failed_publish_emits_nothing`)
- **WHEN** a publish fails and its transaction rolls back
- **THEN** no event is sent

#### Scenario: Delete sends PageDeleted after commit (`delete_emits_page_deleted_after_commit`)
- **WHEN** a page at version 3 owned by session A, with a Taken answer, is deleted
- **THEN** subscribers receive exactly one event for it, `PageDeleted {page, version: 3, session: A}`, after the change is committed, and none for the answer

#### Scenario: Runs and the setting (`run_and_setting_changes_emit_events`)
- **WHEN** a run is opened and closed, and the setting is turned on
- **THEN** subscribers receive `RunChanged {open: true}`, `RunChanged {open: false}` and `SettingChanged {unattended: true}`, each after its commit
