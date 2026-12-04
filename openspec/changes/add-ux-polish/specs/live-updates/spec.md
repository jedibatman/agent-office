# Spec Delta: Live Updates

## ADDED Requirements

### Requirement: Session and Pin Events
Besides the events in "Change Events After Commit", the service SHALL send `SessionChanged {session, turn}` when a hook leaves a session's turn different from the turn it read just before the hook (with the stale-turn rule applied, and idle for a session not seen before), and `PagePinned {page, pinned}` when a page's pin changes. Each SHALL be sent only after its transaction commits. Subscribers that don't know an event type SHALL ignore it.

#### Scenario: A turn change sends one event (`turn_change_emits_session_changed_once`)
- **WHEN** a session sends `user_prompt_submit`, then three `post_tool_use`, then `stop_idle`
- **THEN** subscribers receive exactly two `SessionChanged` events for it, `busy` then `idle`, each after its commit

#### Scenario: Busy after a stale turn (`busy_hook_after_stale_turn_emits_session_changed`)
- **WHEN** a session's last hook was a `post_tool_use` 30 minutes and 1 ms ago, and another `post_tool_use` arrives
- **THEN** a `SessionChanged` event with `busy` is sent

#### Scenario: Pins send events (`pin_change_emits_page_pinned`)
- **WHEN** a page is pinned and then unpinned
- **THEN** subscribers receive `PagePinned {pinned: true}` and then `PagePinned {pinned: false}`, each after its commit

#### Scenario: Wait ignores them (`wait_ignores_session_and_pin_events`)
- **WHEN** `agent-office wait` is waiting for a session and that session's turn changes and one of its pages is pinned
- **THEN** `wait` keeps waiting, and returns only when an answer is held for it
