## MODIFIED Requirements

### Requirement: Session Routes
The socket SHALL serve `POST /signals` (record a lifecycle signal with `{session, folder, records_dir, signal, keep_turn?, path?, host_ref?, host?}`, reply 204) and `GET /sessions/{id}` (a session's status, including `run_open`), with the same authentication and error shape as the other routes. `POST /sessions/hook` SHALL NOT be served, and `GET /sessions/hook` SHALL be the status of the session whose id is `hook`, like any other id.

#### Scenario: Record then read (`session_routes_over_socket`)
- **WHEN** a client posts a `start` signal with a `path` to `POST /signals` and then reads `GET /sessions/{id}`
- **THEN** it gets the session's status with `turn: "idle"` and `run_open: false`

#### Scenario: Old names refused (`old_hook_route_and_fields_are_refused`)
- **WHEN** a client posts to `POST /sessions/hook`, publishes with `config_dir`, or posts a signal with `event`
- **THEN** the first gets 404 `not_found` and the others 422 `invalid_data`, and nothing is written

#### Scenario: Host reference on the socket (`signal_route_takes_host_ref`)
- **WHEN** a client posts a signal with a good `host_ref`, one with `host_ref: null`, and one with `host_ref: "a/b"`
- **THEN** the first two get 204 and the third 422 `invalid_data` naming `host_ref`

## ADDED Requirements

### Requirement: Requests Name Their Host
`POST /signals` and `POST /pages` SHALL take an optional `host`, the id of the agent host the session runs in. Without it, or with null, the host SHALL be `claude-code`, so a client from before this field keeps working. A malformed one SHALL get 422 `invalid_data` naming `host`. A well-formed id this build doesn't know SHALL be stored as it is.

#### Scenario: Default and named (`host_defaults_to_the_first_host_over_socket`)
- **WHEN** a client posts a signal and a page without `host`, a signal with `host: null`, and a signal and a page with `host: "other-host"`, each for its own session
- **THEN** all succeed, the first three sessions read `claude-code` in the database and the others `other-host`

#### Scenario: Refused (`malformed_host_is_422_over_socket`)
- **WHEN** a signal and a publish carry `host: "Bad Host"`
- **THEN** each gets 422 `invalid_data` naming `host`, and nothing is written
