# Spec Delta: Session Tracking

## MODIFIED Requirements

### Requirement: Session Status
`GET /sessions/{id}` SHALL return `{id, turn, last_hook_ms, owns_pages, held, waiting, run_open}`: `turn` is `busy` or `idle`, `last_hook_ms` is null for a session seen only through publishing, `owns_pages` is true when it owns at least one page, `held` is its held count, `waiting` is true while at least one `wait` for it is connected, and `run_open` is true while it has an open unattended run. An unknown session SHALL be `NotFound` (404 `not_found` on the socket).

#### Scenario: Status of a publishing session (`session_status_reports_pages_and_held`)
- **WHEN** a session has published a page with one answer held and has sent no hook
- **THEN** its status has `owns_pages: true`, `held: 1`, `last_hook_ms: null`, `turn: "idle"` and `run_open: false`

#### Scenario: Open run reported (`session_status_reports_open_run`)
- **WHEN** a session has an open run
- **THEN** its status has `run_open: true`, and `false` once the run is closed

#### Scenario: Unknown session in the store (`session_status_unknown_is_not_found`)
- **WHEN** the store is asked for the status of a session it has never seen
- **THEN** it returns `NotFound`

#### Scenario: Unknown session on the socket (`get_session_unknown_is_404`)
- **WHEN** a client reads `GET /sessions/{id}` for a session the store has never seen
- **THEN** it gets 404 `not_found`

## ADDED Requirements

### Requirement: Hooks Record the Session's PATH
`POST /sessions/hook` SHALL accept an optional `path`. One of at most 16 KiB SHALL be stored as the session's `PATH`; a longer or missing one SHALL leave the stored value unchanged.

#### Scenario: PATH recorded (`hook_records_path_up_to_16_kib`)
- **WHEN** a hook event carries a `path`, and a later one carries a 17 KiB `path`, and a later one none
- **THEN** the stored `PATH` is the first one throughout
