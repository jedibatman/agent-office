## MODIFIED Requirements

### Requirement: Session and Pin Events
Besides the events in "Change Events After Commit", the service SHALL send `SessionChanged {session, turn}` when a lifecycle signal changes a session's turn, whether that turn was interrupted, its agent host or its stored host reference (one event when it changes several), and `PagePinned {page, pinned}` when a page's pin changes, each only after its transaction commits. Subscribers that don't know an event type SHALL ignore it.

#### Scenario: A turn change sends one event (`turn_change_emits_session_changed_once`)
- **WHEN** a session sends `prompt`, then three `step`, then `stop_idle`
- **THEN** subscribers receive exactly two `SessionChanged` events for it, `busy` then `idle`, each after its commit

#### Scenario: A changed host sends one event (`signal_sets_the_sessions_host`)
- **WHEN** a session stored with one host sends `stop_idle` from another host while idle, sends it again from that host, and then sends `prompt` from the first host
- **THEN** subscribers receive `SessionChanged` with `idle` for the first signal, nothing for the second, and one `SessionChanged` with `busy` for the third

#### Scenario: Interrupted while idle (`interrupt_of_an_idle_turn_emits_session_changed`)
- **WHEN** an idle session sends `interrupt` with `keep_turn`, then `interrupt` twice
- **THEN** subscribers receive one `SessionChanged` with `idle`, for the second signal

#### Scenario: Mark cleared by a start (`start_after_an_interrupt_emits_session_changed`)
- **WHEN** an interrupted session sends `start` twice
- **THEN** subscribers receive one `SessionChanged` with `idle`, for the first

#### Scenario: Pins send events (`pin_change_emits_page_pinned`)
- **WHEN** a page is pinned and then unpinned
- **THEN** subscribers receive `PagePinned {pinned: true}` and then `PagePinned {pinned: false}`, each after its commit

#### Scenario: Wait ignores them (`wait_ignores_session_and_pin_events`)
- **WHEN** `agent-office wait` is waiting for a session and that session's turn changes and one of its pages is pinned
- **THEN** `wait` keeps waiting, and returns only when an answer is held for it

## REMOVED Requirements

### Requirement: When a Turn Counts as Changed
**Reason**: it hid a change of the stored turn behind a stale one, and the service decides by the stored turn whether to wake a session.

**Migration**: "A Changed Turn" and "A Long Busy Turn Refreshes" replace it. A subscriber gets an event it didn't get before when a session's turn ends after 30 quiet minutes.

## ADDED Requirements

### Requirement: A Changed Turn
A signal SHALL count as changing the turn when the turn after it differs from the turn read just before it, with the stale-turn rule applied and idle for a session not seen before, or from the turn that was stored.

#### Scenario: Busy after a stale turn (`busy_hook_after_stale_turn_emits_session_changed`)
- **WHEN** a session's last signal was a `step` 30 minutes and 1 ms ago, and another `step` arrives
- **THEN** a `SessionChanged` event with `busy` is sent

#### Scenario: Idle after a stale turn (`idle_hook_after_stale_turn_emits_session_changed`)
- **WHEN** a session's last signal was a `step` 30 minutes and 1 ms ago, and a `stop_idle` arrives, and then another
- **THEN** one `SessionChanged` event with `idle` is sent, for the first

### Requirement: A Long Busy Turn Refreshes
A signal that leaves the turn busy SHALL also count as changing it when it falls in a different 5-minute window (its time divided by 300000 ms, rounded down) from the session's previous signal, or there was none, so a browser's last hook time never falls far behind in a long turn.

#### Scenario: Long busy turn refreshes (`busy_hook_refreshes_after_five_minutes`)
- **WHEN** a session turns busy at the start of a 5-minute window, a `step` arrives 4 minutes later, and another arrives 6 minutes after that one
- **THEN** the first sends nothing and the second sends `SessionChanged` with `busy`

#### Scenario: Hooks seconds apart refresh once per window (`busy_hooks_seconds_apart_refresh_each_window`)
- **WHEN** a session turns busy at the start of a 5-minute window and a `step` arrives every 30 seconds for 12 minutes
- **THEN** it sends `SessionChanged` with `busy` for the turn change and once more at the first signal of each window crossed (5 and 10 minutes in), and nothing else
