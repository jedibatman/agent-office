## ADDED Requirements

### Requirement: Question Setting Event
The service SHALL send `AskOnPagesChanged {on}` when Keep Questions on Pages changes, only after its transaction commits. It SHALL start no unattended run and wake no session.

#### Scenario: One event (`ask_on_pages_change_emits_after_commit`)
- **WHEN** the setting is turned on and then off
- **THEN** subscribers receive `AskOnPagesChanged {on: true}` and `AskOnPagesChanged {on: false}`, each after its commit
