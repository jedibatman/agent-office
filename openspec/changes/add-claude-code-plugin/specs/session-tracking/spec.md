# Spec Delta: Session Tracking

## Purpose

What the service knows about each Claude Code session from its hooks: when it was last heard from, whether a turn is running, and whether a background `wait` is listening for it.

## ADDED Requirements

### Requirement: Hook Events Record Activity
`POST /sessions/hook` with `{session, folder, config_dir, event}` SHALL insert or update the session's row (folder and config dir updated, `last_seen_ms` and `last_hook_ms` set to now) and set its turn: `session_start` and `stop_idle` set it idle; `user_prompt_submit`, `post_tool_use` and `stop_delivered` set it busy. Any other `event`, a bad session id, or a relative `folder` or `config_dir` SHALL be refused with 422 `invalid_data` naming the field, writing nothing.

#### Scenario: First hook registers the session (`hook_event_registers_new_session`)
- **WHEN** a `session_start` event arrives for a session the store has never seen
- **THEN** the session's row exists with its folder and config dir, and its turn is idle

#### Scenario: Prompt starts a turn (`user_prompt_submit_sets_busy`)
- **WHEN** a `user_prompt_submit` event arrives
- **THEN** the session's turn is busy

#### Scenario: Empty stop ends a turn (`stop_idle_sets_idle`)
- **WHEN** a `stop_idle` event arrives after a `post_tool_use`
- **THEN** the session's turn is idle

#### Scenario: Unknown event (`unknown_hook_event_is_refused`)
- **WHEN** `POST /sessions/hook` carries `event: "pre_compact"`
- **THEN** it gets 422 `invalid_data` naming `event`, and nothing is written

### Requirement: Stale Turns Count as Over
A turn SHALL read as idle once 30 minutes have passed since the session's last hook, whatever was last recorded.

#### Scenario: Busy turn with no hook for 30 minutes (`busy_turn_without_hook_for_30_min_reads_idle`)
- **WHEN** a session's last hook was a `post_tool_use` 30 minutes and 1 ms ago
- **THEN** its status reports the turn as idle

### Requirement: Session Status
`GET /sessions/{id}` SHALL return `{id, turn, last_hook_ms, owns_pages, held, waiting}`: `turn` is `busy` or `idle`, `last_hook_ms` is null for a session seen only through publishing, `owns_pages` is true when it owns at least one page, `held` is its held count, and `waiting` is true while at least one `wait` for it is connected. An unknown session SHALL get 404 `not_found`; a bad id 422 `invalid_data`.

#### Scenario: Status of a publishing session (`session_status_reports_pages_and_held`)
- **WHEN** a session has published a page with one answer held and has sent no hook
- **THEN** its status has `owns_pages: true`, `held: 1`, `last_hook_ms: null`, `turn: "idle"` and `waiting: false`

#### Scenario: Unknown session (`get_session_unknown_is_404`)
- **WHEN** a client reads the status of a session the store has never seen
- **THEN** it gets 404 `not_found`

### Requirement: Connected Waits Are Counted
A `GET /events?session=<id>` subscriber SHALL count as a connected `wait` for that session from when its stream starts until it disconnects. The count SHALL live only in the service's memory: a service restart starts it at zero, and a `wait` that reconnects counts again. A subscriber without `session` SHALL count for no session.

#### Scenario: Wait is listening (`waiting_counts_events_subscriber_with_session`)
- **WHEN** an `/events?session=` subscriber for a session is connected
- **THEN** the session's status has `waiting: true`

#### Scenario: Wait has exited (`waiting_drops_when_subscriber_disconnects`)
- **WHEN** that subscriber disconnects (for example, `wait` exits because an answer is held)
- **THEN** the session's status has `waiting: false`

### Requirement: Answers Stay With the Page's Session
A new session id SHALL NOT receive answers held for pages another session owns, even in the same folder (owner decision 12/3/2026, for `/clear`). Republishing the page from the new session takes it over and moves its held answers, as M1's take-over does.

#### Scenario: New session in the same folder (`new_session_in_same_folder_gets_no_old_answers`)
- **WHEN** session A owns a page with an answer held, and session B registers in the same folder and runs a hook
- **THEN** B's hook delivers nothing, and the answer is still held for A
