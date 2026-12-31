## MODIFIED Requirements

### Requirement: Owner Status Says Since When Nobody Listens
Each owner status in `GET /api/pages`, `GET /api/pages/{id}` and `POST /api/page-previews` SHALL carry `not_listening_since_ms`: for a session whose host wakes itself with a wait, null while at least one is connected, else the time in milliseconds since when none has been (for other hosts, see When a Nudged Session Is Not Listening). It SHALL be read after the reply's position. It is the raw time: the service applies no delay to it.

#### Scenario: The three reads agree (`api_owner_reads_carry_not_listening_since`)
- **WHEN** a session that owns a page has no wait, then one connects, then it disconnects, and the page list, the page and its preview are read each time
- **THEN** all three carry the service's start time, then null, then one and the same time no earlier than the disconnect

## ADDED Requirements

### Requirement: When a Nudged Session Is Not Listening
For a session whose host is woken by a nudge, `not_listening_since_ms` SHALL be null while the session has sent a signal, its last turn wasn't interrupted, its host says it is open and it has no stuck answer (`session-wake`, A Stuck Answer Shows). Otherwise it SHALL be the time that answer has been stuck since, else the time of the last signal, else the service's start. Connected waits SHALL NOT count. No reply SHALL hold the host or the records folder.

#### Scenario: Open and closed (`api_owner_nudged_session_follows_its_lock`)
- **WHEN** the page of an idle Codex session is read while its lock is held, and after the lock is released
- **THEN** `not_listening_since_ms` is null, then the time of its last signal, and no reply names `codex` or the records folder

#### Scenario: Interrupted (`api_owner_interrupted_session_is_not_listening`)
- **WHEN** an open Codex session with nothing held is interrupted, and its next turn then starts and ends
- **THEN** `not_listening_since_ms` is the time of the interruption's signal, then null

#### Scenario: Hooks never heard (`api_owner_unheard_codex_session_is_not_listening`)
- **WHEN** a Codex session that never sent a signal owns a page, with its lock held
- **THEN** `not_listening_since_ms` is the service's start

#### Scenario: Told to look again (`closed_session_with_an_answer_sends_listening_changed`)
- **WHEN** an answer is held for an idle Codex session found closed
- **THEN** one `ListeningChanged` is sent for the session, and an open page shows "Not listening, answer not delivered" without a reload
