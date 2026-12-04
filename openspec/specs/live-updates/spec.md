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
Besides the events in "Change Events After Commit", the service SHALL send `RunChanged {session, run, open}` when a run opens and when it closes, and `SettingChanged {unattended}` when the unattended setting changes, each only after its transaction commits.

#### Scenario: Runs and the setting (`run_and_setting_changes_emit_events`)
- **WHEN** a run is opened and closed, and the setting is turned on
- **THEN** subscribers receive `RunChanged {open: true}`, `RunChanged {open: false}` and `SettingChanged {unattended: true}`, each after its commit
