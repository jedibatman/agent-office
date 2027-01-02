# live-updates Specification

## Purpose

Tells browsers, `wait` and hooks the moment anything changes, with no polling, and lets a subscriber that reconnects or falls behind catch up to the current state without a gap.

## Requirements

### Requirement: Change Events After Commit
After each committed change the service SHALL send an event: `PageChanged {page, version, revision, session}`, `AnswerChanged {answer, page, session, status}` or `PageDeleted {page, version, session}`, where `PageDeleted` names the page's last version and the session that owned it. Events SHALL be sent only after the transaction commits; a rollback SHALL send none. Answers removed with a deleted page SHALL send no `AnswerChanged`.

#### Scenario: Publish sends PageChanged after commit (`publish_emits_page_changed_after_commit`)
- **WHEN** an agent publishes a page
- **THEN** subscribers receive `PageChanged` for it, and only after the change is committed

#### Scenario: Failed publish sends nothing (`failed_publish_emits_nothing`)
- **WHEN** a publish fails and its transaction rolls back
- **THEN** no event is sent

#### Scenario: Delete sends PageDeleted after commit (`delete_emits_page_deleted_after_commit`)
- **WHEN** a page at version 3 owned by session A, with a Taken answer, is deleted
- **THEN** subscribers receive exactly one event for it, `PageDeleted {page, version: 3, session: A}`, after the change is committed, and none for the answer

### Requirement: Answer Events Carry the Session
Every answer status change SHALL send `AnswerChanged` carrying the session that owns the page: submit, claim, ack, release, lease expiry, take-over and set-aside.

#### Scenario: Submit, claim and ack (`submit_claim_ack_emit_answer_changed_with_session`)
- **WHEN** an answer is submitted, claimed and acked
- **THEN** each step sends `AnswerChanged` with the owning session and the new status

#### Scenario: Lease expiry (`lease_expiry_emits_answer_changed`)
- **WHEN** a lease expires and the answer returns to Held
- **THEN** `AnswerChanged` is sent with status Held

#### Scenario: Take-over (`takeover_emits_answer_changed_with_new_session`)
- **WHEN** a page is taken over by another session
- **THEN** `AnswerChanged` is sent for every held answer of that page, carrying the new session; a claimed answer sends its event later, when it is acked or its lease expires

### Requirement: Event Position by Boot and Sequence
Every event SHALL be wrapped in an envelope with a `boot` id, which is new on every service start, and a `seq` that counts up from 1 within each boot and strictly increases.

#### Scenario: Sequence strictly increases (`seq_strictly_increases`)
- **WHEN** many changes are made in one boot
- **THEN** each envelope's `seq` is exactly one more than the previous one, starting at 1

### Requirement: Catch-Up Without a Gap
A snapshot read and a single page read SHALL each carry the `(boot, seq)` position at read time. A client that subscribes first, then reads a snapshot, then applies only events with a higher `seq` SHALL miss no change. If `boot` changes, the client SHALL read a fresh snapshot.

#### Scenario: Snapshot plus events has no gap (`snapshot_position_plus_events_has_no_gap`)
- **WHEN** a client subscribes, reads a snapshot during concurrent writes, and applies later events with a higher `seq`
- **THEN** the client's view matches the store with no missed change

#### Scenario: Page read carries the position (`page_carries_boot_and_seq`)
- **WHEN** a client reads one page
- **THEN** the reply carries the current `boot` and `seq`

#### Scenario: Service restarted (`reopened_store_has_new_boot_and_seq_from_1`)
- **WHEN** the store is opened again after a restart
- **THEN** it has a new `boot` and its `seq` starts again from 1, so a client that sees the different `boot` reads a fresh snapshot

### Requirement: Resync for Lagging Subscribers
A subscriber that falls behind the event buffer SHALL receive `Resync` and then read a fresh snapshot.

#### Scenario: Lagged subscriber (`lagged_subscriber_gets_resync`)
- **WHEN** a subscriber on the events stream falls behind by more than the buffer holds
- **THEN** it receives `Resync`

### Requirement: No Polling
Browsers, `wait` and hooks SHALL be woken by change events, never by polling.

#### Scenario: Wait is woken by an event (`wait_returns_on_new_answer`; no-polling is a code-review check)
- **WHEN** `agent-office wait` is waiting and an answer becomes held for its session
- **THEN** it returns because of the event, without polling the store

### Requirement: Run and Setting Events
Besides the events in "Change Events After Commit", the service SHALL send `RunChanged {session, run, open}` when a run opens and when it closes, and `SettingChanged {unattended}` when the unattended setting changes, each only after its transaction commits. It SHALL also send `UpdateChanged` (no fields) when the update setting or update state changes, only after its transaction commits.

#### Scenario: Runs and the setting (`run_and_setting_changes_emit_events`)
- **WHEN** a run is opened and closed, and the setting is turned on
- **THEN** subscribers receive `RunChanged {open: true}`, `RunChanged {open: false}` and `SettingChanged {unattended: true}`, each after its commit

#### Scenario: Update changes (`update_changes_emit_events_after_commit`)
- **WHEN** the update mode changes, a check records a new release, and a write of the update state rolls back
- **THEN** subscribers receive one `UpdateChanged` for each of the first two, each after its commit, and none for the rollback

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

### Requirement: Reply Events
Besides the events in "Change Events After Commit", the service SHALL send `ReplyAdded {reply, page, thread, session}` when a reply is stored, only after its transaction commits, with `session` the session that owns the page. A resend that returns an existing reply, and replies removed with a deleted page, SHALL send none.

#### Scenario: A reply sends one event (`reply_emits_reply_added_after_commit`)
- **WHEN** a session replies to a message, sends the same reply again with its client id, and then a reply is refused
- **THEN** subscribers receive exactly one `ReplyAdded` with the reply's id, page, thread and session, after the commit

### Requirement: Who Listens for Replies
An open page view SHALL read its page again on a `ReplyAdded` for that page. The page list, Waiting on You, notifications, toasts, `wait`, the hooks and the reopen runner SHALL NOT act on it.

#### Scenario: The page reads again (`page_reads_again_on_reply_added`)
- **WHEN** a page view and the page list are open and a `ReplyAdded` for that page arrives with a newer `seq`
- **THEN** the page view reads its page once more, and the page list makes no read

### Requirement: Listening Events
Besides the events in "Change Events After Commit", the service SHALL send `ListeningChanged {session}` when a session's connected waits go from none to one or from one to none, or when Listening Events of the Wake Loop says so, and only then. This event alone follows no commit: it SHALL be sent after the count has changed. A read that carries a position SHALL read the count after that position, so a client that applies events with a higher `seq` misses no change.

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

### Requirement: Question Setting Event
The service SHALL send `AskOnPagesChanged {on}` when Keep Questions on Pages changes, only after its transaction commits. It SHALL start no unattended run and wake no session.

#### Scenario: One event (`ask_on_pages_change_emits_after_commit`)
- **WHEN** the setting is turned on and then off
- **THEN** subscribers receive `AskOnPagesChanged {on: true}` and `AskOnPagesChanged {on: false}`, each after its commit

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

### Requirement: Listening Events of the Wake Loop
The service SHALL also send `ListeningChanged {session}` when it finds that it can't wake a session with a held answer, for a reason that doesn't pass by itself, and when such a session's answer gets stuck (`session-wake`, "A Stuck Answer Shows"): once each time. A wait for a turn to settle, for another wake or for an update passes by itself and SHALL send none.

#### Scenario: Closed (`closed_session_with_an_answer_sends_listening_changed`, `each_closing_is_announced_once`)
- **WHEN** an answer is held for an idle Codex session that is closed, and the service looks several times
- **THEN** one `ListeningChanged` is sent for it, and one more when it was opened and is found closed again

#### Scenario: Other reasons (`missing_lock_folder_sends_listening_changed`, `session_with_another_codex_home_is_not_listening`)
- **WHEN** an answer is held for an idle Codex session whose lock folder is missing, and for one with another `CODEX_HOME`
- **THEN** `ListeningChanged` is sent for each

#### Scenario: Stuck (`timed_out_wake_reads_not_listening`)
- **WHEN** a wake is cut off, no signal follows for 2 minutes and the answer is still held
- **THEN** one `ListeningChanged` is sent
