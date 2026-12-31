## MODIFIED Requirements

### Requirement: Session and Pin Events
Besides the events in "Change Events After Commit", the service SHALL send `SessionChanged {session, turn}` when a lifecycle signal changes a session's turn, its agent host or its stored host reference (one event when it changes several), and `PagePinned {page, pinned}` when a page's pin changes, each only after its transaction commits. Subscribers that don't know an event type SHALL ignore it.

#### Scenario: A turn change sends one event (`turn_change_emits_session_changed_once`)
- **WHEN** a session sends `prompt`, then three `step`, then `stop_idle`
- **THEN** subscribers receive exactly two `SessionChanged` events for it, `busy` then `idle`, each after its commit

#### Scenario: A changed host sends one event (`signal_sets_the_sessions_host`)
- **WHEN** a session stored with one host sends `stop_idle` from another host while idle, sends it again from that host, and then sends `prompt` from the first host
- **THEN** subscribers receive `SessionChanged` with `idle` for the first signal, nothing for the second, and one `SessionChanged` with `busy` for the third

#### Scenario: Pins send events (`pin_change_emits_page_pinned`)
- **WHEN** a page is pinned and then unpinned
- **THEN** subscribers receive `PagePinned {pinned: true}` and then `PagePinned {pinned: false}`, each after its commit

#### Scenario: Wait ignores them (`wait_ignores_session_and_pin_events`)
- **WHEN** `agent-office wait` is waiting for a session and that session's turn changes and one of its pages is pinned
- **THEN** `wait` keeps waiting, and returns only when an answer is held for it
