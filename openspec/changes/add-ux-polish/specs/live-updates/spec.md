# Spec Delta: Live Updates

## ADDED Requirements

### Requirement: Session and Pin Events
Besides the events in "Change Events After Commit", the service SHALL send `SessionChanged {session, turn}` when a hook changes a session's turn, and `PagePinned {page, pinned}` when a page's pin changes, each only after its transaction commits. Subscribers that don't know an event type SHALL ignore it.

#### Scenario: A turn change sends one event (`turn_change_emits_session_changed_once`)
- **WHEN** a session sends `user_prompt_submit`, then three `post_tool_use`, then `stop_idle`
- **THEN** subscribers receive exactly two `SessionChanged` events for it, `busy` then `idle`, each after its commit

#### Scenario: Pins send events (`pin_change_emits_page_pinned`)
- **WHEN** a page is pinned and then unpinned
- **THEN** subscribers receive `PagePinned {pinned: true}` and then `PagePinned {pinned: false}`, each after its commit

#### Scenario: Wait ignores them (`wait_ignores_session_and_pin_events`)
- **WHEN** `agent-office wait` is waiting for a session and that session's turn changes and one of its pages is pinned
- **THEN** `wait` keeps waiting, and returns only when an answer is held for it

### Requirement: When a Turn Counts as Changed
A hook SHALL count as changing the turn when the turn after it differs from the turn read just before it (with the stale-turn rule applied, and idle for a session not seen before), or when the turn after it is busy and the hook falls in a different 5-minute window (its time divided by 300000 ms, rounded down) from the session's previous hook, or the session had no previous hook, so a browser's last hook time never falls far behind during a long turn, even when hooks arrive seconds apart.

#### Scenario: Long busy turn refreshes (`busy_hook_refreshes_after_five_minutes`)
- **WHEN** a session turns busy at the start of a 5-minute window, a `post_tool_use` arrives 4 minutes later, and another arrives 6 minutes after that one
- **THEN** the first sends nothing and the second sends `SessionChanged` with `busy`

#### Scenario: Hooks seconds apart refresh once per window (`busy_hooks_seconds_apart_refresh_each_window`)
- **WHEN** a session turns busy at the start of a 5-minute window and a `post_tool_use` arrives every 30 seconds for 12 minutes
- **THEN** it sends `SessionChanged` with `busy` for the turn change and once more at the first hook of each window crossed (5 and 10 minutes in), and nothing else

#### Scenario: Busy after a stale turn (`busy_hook_after_stale_turn_emits_session_changed`)
- **WHEN** a session's last hook was a `post_tool_use` 30 minutes and 1 ms ago, and another `post_tool_use` arrives
- **THEN** a `SessionChanged` event with `busy` is sent

#### Scenario: Idle after a stale turn (`idle_hook_after_stale_turn_sends_nothing`)
- **WHEN** a session's last hook was a `post_tool_use` 30 minutes and 1 ms ago, and a `stop_idle` arrives
- **THEN** no `SessionChanged` event is sent, since the turn already read idle
