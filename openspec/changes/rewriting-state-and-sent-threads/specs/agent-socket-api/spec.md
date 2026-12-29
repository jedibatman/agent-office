## MODIFIED Requirements

### Requirement: Socket Routes
The socket SHALL serve JSON routes with snake_case fields: `POST /pages`, `GET /pages`, `GET /pages/{id}`, `DELETE /pages/{id}`, `PATCH /pages/{id}/state?if_revision=`, `POST /answers`, `POST /answers/claim`, `/renew`, `/ack`, `/release`, `GET /answers/held?session=` (returns `{count, pages: [id], rewriting: [id]}`), `POST /pair-codes` (returns `{code, expires_ms}`, see `browser-access`), `POST /assets` (raw image bytes in, JSON out; see Asset Upload Route), `GET /events` (SSE of envelopes) and `GET /ping`.

#### Scenario: Publish then read (`publish_then_get_over_socket`)
- **WHEN** an agent posts a page to `POST /pages` and then reads `GET /pages/{id}`
- **THEN** it gets back the page at version 1

#### Scenario: List pages (`get_pages_lists_summaries_over_socket`)
- **WHEN** two pages are published and a client reads `GET /pages`
- **THEN** it gets both page summaries

#### Scenario: Held answers route (`held_route_returns_count_and_pages`)
- **WHEN** a session has Held answers on two pages and a client reads `GET /answers/held?session=`
- **THEN** it gets `{count, pages, rewriting}` with the held count and both page ids

#### Scenario: Bad session or folder (`bad_session_or_folder_is_refused_over_socket`)
- **WHEN** `POST /pages`, `POST /answers/claim` or `GET /answers/held` carries a session id outside `[A-Za-z0-9_-]{1,128}` (or starting with `-`), or a publish carries a relative `folder` or `records_dir`
- **THEN** the request gets 422 `invalid_data` naming `session`, `folder` or `records_dir`, and nothing is written

#### Scenario: Claim, renew and ack (`claim_renew_ack_over_socket`)
- **WHEN** a client claims with `{session, max}`, renews and then acks with the returned tokens
- **THEN** the answers are Taken and the replies are `{done: [ids], lost: [{id, code}]}`

#### Scenario: Pair code over the socket only (`pair_codes_route_is_socket_only`)
- **WHEN** `POST /pair-codes` is called on the socket with the token, and `POST /pair-codes` is called on loopback TCP
- **THEN** the socket returns `{code, expires_ms}` and TCP gets 404 `not_found`

### Requirement: Error Shape
Errors SHALL be JSON `{code, detail}`, where `code` is the error's fixed lowercase code and `detail` never contains page data. A data path in `detail` SHALL be cut to 200 characters. A body nested past the depth limit SHALL get `TooLarge{what:"depth"}` before it is parsed. A body that isn't one JSON object, or has bytes after it, SHALL get 422 `invalid_data` at `body`.

#### Scenario: Stable error codes (`error_codes_are_stable`)
- **WHEN** each error variant (`NotFound`, `Exists`, `TooLarge`, `InvalidData`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `VersionGone`, `LeaseLost`, `BadTransition`, `RunOpen`, `NotOwner`, `Protected`, `AnswersPending`, `PageRewriting`, `SocketPathTooLong`, `AlreadyRunning`, `Io`, `Db`) is mapped
- **THEN** each maps to a fixed lowercase code string

#### Scenario: Deep body (`deep_json_is_too_large_over_socket`)
- **WHEN** a request body is nested 200 levels deep, past the parser's own limit
- **THEN** it gets 413 `too_large` with detail `too_large: depth`, while data at exactly 32 levels still passes the depth check

#### Scenario: Undecodable page id (`undecodable_page_id_is_json_invalid_data`)
- **WHEN** `GET /pages/%FF`, `DELETE /pages/%FF` or `PATCH /pages/%FF/state` is requested
- **THEN** it gets 422 with `{"code": "invalid_data", "detail": "invalid_data: id"}`

#### Scenario: Long path in detail (`long_path_in_detail_is_capped`)
- **WHEN** a refusal names a data path longer than 200 characters
- **THEN** `detail` shows only its first 200 characters

#### Scenario: Unknown page (`unknown_page_is_404_not_found`)
- **WHEN** a client reads a page id that does not exist
- **THEN** it gets 404 with `{code, detail}` carrying the `NotFound` code

#### Scenario: One object only (`trailing_bytes_after_body_are_invalid_data`, `agent_mode_route_rejects_bad_body`)
- **WHEN** `PATCH /pages/{id}/state` gets `{}x`, `{} {}` or `[]`, and `POST /updates/mode` gets a JSON string, an array, or an object followed by more bytes
- **THEN** each gets 422 `{"code": "invalid_data", "detail": "invalid_data: body"}`

### Requirement: Error to HTTP Status
Errors SHALL map to HTTP status: `NotFound` 404; `Exists`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `LeaseLost`, `BadTransition`, `VersionGone`, `RunOpen`, `NotOwner`, `Protected`, `AnswersPending` and `PageRewriting` 409; `TooLarge` 413; `InvalidData` 422; all others 500. Authentication failures SHALL be 401. Update errors SHALL map as `self-update`'s Update Error Codes lists.

#### Scenario: Status per error (`error_codes_map_to_http_status`)
- **WHEN** a request fails with each error variant in turn
- **THEN** the reply status matches the mapping

#### Scenario: Update errors (`update_error_codes_map_to_status_and_exit`)
- **WHEN** each update error is mapped
- **THEN** its status matches `self-update`'s list
