## MODIFIED Requirements

### Requirement: Socket Routes
The socket SHALL serve JSON routes with snake_case fields: `POST /pages`, `GET /pages`, `GET /pages/{id}`, `DELETE /pages/{id}`, `PATCH /pages/{id}/state?if_revision=`, `POST /answers`, `POST /answers/claim`, `/renew`, `/ack`, `/release`, `GET /answers/held?session=` (returns `{count, pages: [id]}`), `POST /pair-codes` (returns `{code, expires_ms}`, see `browser-access`), `GET /events` (SSE of envelopes) and `GET /ping`.

#### Scenario: Publish then read (`publish_then_get_over_socket`)
- **WHEN** an agent posts a page to `POST /pages` and then reads `GET /pages/{id}`
- **THEN** it gets back the page at version 1

#### Scenario: List pages (`get_pages_lists_summaries_over_socket`)
- **WHEN** two pages are published and a client reads `GET /pages`
- **THEN** it gets both page summaries

#### Scenario: Held answers route (`held_route_returns_count_and_pages`)
- **WHEN** a session has Held answers on two pages and a client reads `GET /answers/held?session=`
- **THEN** it gets `{count, pages}` with the held count and both page ids

#### Scenario: Bad session or folder (`bad_session_or_folder_is_refused_over_socket`)
- **WHEN** `POST /pages`, `POST /answers/claim` or `GET /answers/held` carries a session id outside `[A-Za-z0-9_-]{1,128}` (or starting with `-`), or a publish carries a relative `folder` or `records_dir`
- **THEN** the request gets 422 `invalid_data` naming `session`, `folder` or `records_dir`, and nothing is written

#### Scenario: Claim, renew and ack (`claim_renew_ack_over_socket`)
- **WHEN** a client claims with `{session, max}`, renews and then acks with the returned tokens
- **THEN** the answers are Taken and the replies are `{done: [ids], lost: [{id, code}]}`

#### Scenario: Pair code over the socket only (`pair_codes_route_is_socket_only`)
- **WHEN** `POST /pair-codes` is called on the socket with the token, and `POST /pair-codes` is called on loopback TCP
- **THEN** the socket returns `{code, expires_ms}` and TCP gets 404 `not_found`

### Requirement: Session Routes
The socket SHALL serve `POST /signals` (record a lifecycle signal with `{session, folder, records_dir, signal, keep_turn?, path?}`, reply 204) and `GET /sessions/{id}` (a session's status, including `run_open`), with the same authentication and error shape as the other routes. `POST /sessions/hook` SHALL NOT be served, and `GET /sessions/hook` SHALL be the status of the session whose id is `hook`, like any other id.

#### Scenario: Record then read (`session_routes_over_socket`)
- **WHEN** a client posts a `start` signal with a `path` to `POST /signals` and then reads `GET /sessions/{id}`
- **THEN** it gets the session's status with `turn: "idle"` and `run_open: false`

#### Scenario: Old names refused (`old_hook_route_and_fields_are_refused`)
- **WHEN** a client posts to `POST /sessions/hook`, publishes with `config_dir`, or posts a signal with `event`
- **THEN** the first gets 404 `not_found` and the others 422 `invalid_data`, and nothing is written
