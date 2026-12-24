## ADDED Requirements

### Requirement: Listening Events
Besides the events in "Change Events After Commit", the service SHALL send `ListeningChanged {session}` when a session's connected waits go from none to one and when they go from one to none, and at no other time. Connected waits are not stored, so this event alone follows no commit: it SHALL be sent after the count has changed. A read that carries a position SHALL read the count after that position, so a client that applies events with a higher `seq` misses no change.

#### Scenario: First and last wait (`first_and_last_wait_send_listening_changed`)
- **WHEN** two waits for a session connect one after the other, and then disconnect one after the other
- **THEN** subscribers receive exactly two `ListeningChanged` events for it, one at the first connect and one at the last disconnect

#### Scenario: A read after the event shows the change (`read_after_listening_event_shows_the_change`)
- **WHEN** a wait connects and disconnects many times, and after each `ListeningChanged` a client reads the page list before the wait changes again
- **THEN** each read shows the wait's current state

### Requirement: Who Acts on Listening Events
Open page views, the page list, Waiting on You and previews SHALL read again on a `ListeningChanged` for a session they show, and the status menu SHALL read again as it does on every event. `wait`, notifications, toasts and the reopen runner SHALL NOT act on it.

#### Scenario: Views read again (`listening_changed_rereads_views_of_that_session`)
- **WHEN** the page list and a page view are open, and a `ListeningChanged` arrives for the page's session and another for a session that owns no listed page
- **THEN** each view reads once more for the first and makes no read for the second

#### Scenario: Previews read again (`store_rereads_watched_entries_on_listening_changed`)
- **WHEN** a preview is watched and a `ListeningChanged` arrives for its owner session
- **THEN** that preview is read again, and previews of other sessions are not

#### Scenario: Wait ignores it (`wait_ignores_listening_events`)
- **WHEN** `agent-office wait` is waiting for a session and a second wait for that session connects and disconnects, and one for another session does the same
- **THEN** `wait` keeps waiting, and returns only when an answer is held for it

#### Scenario: The runner ignores it (`listening_event_wakes_no_run_check`)
- **WHEN** the reopen runner is given a `ListeningChanged` for a session it holds back
- **THEN** the event neither makes a new candidate nor names a session to check again
