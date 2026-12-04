# Spec Delta: Agent Socket API

## MODIFIED Requirements

### Requirement: Socket Routes
The socket SHALL serve JSON routes with snake_case fields: `POST /pages`, `GET /pages`, `GET /pages/{id}`, `PATCH /pages/{id}/state?if_revision=`, `POST /answers`, `POST /answers/claim`, `/renew`, `/ack`, `/release`, `GET /answers/held?session=` (returns `{count, pages: [id]}`), `POST /pair-codes` (returns `{code, expires_ms}`, see `browser-access`), `GET /events` (SSE of envelopes) and `GET /ping`.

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
- **WHEN** `POST /pages`, `POST /answers/claim` or `GET /answers/held` carries a session id outside `[A-Za-z0-9_-]{1,128}` (or starting with `-`), or a publish carries a relative `folder` or `config_dir`
- **THEN** the request gets 422 `invalid_data` naming `session`, `folder` or `config_dir`, and nothing is written

#### Scenario: Claim, renew and ack (`claim_renew_ack_over_socket`)
- **WHEN** a client claims with `{session, max}`, renews and then acks with the returned tokens
- **THEN** the answers are Taken and the replies are `{done: [ids], lost: [{id, code}]}`

#### Scenario: Pair code over the socket only (`pair_codes_route_is_socket_only`)
- **WHEN** `POST /pair-codes` is called on the socket with the token, and `POST /pair-codes` is called on loopback TCP
- **THEN** the socket returns `{code, expires_ms}` and TCP gets 404 `not_found`

### Requirement: Loopback Health Route
TCP SHALL listen on `127.0.0.1` only and serve `GET /healthz`, the browser routes under `/api/` (`browser-api`) and the app shell (`browser-access`), all behind the Host check. `/healthz` and `/ping` SHALL be answered without the store thread. `/healthz` SHALL need no cookie.

#### Scenario: Health while the store is busy (`healthz_answers_while_store_is_busy`)
- **WHEN** the store thread is held busy by a test hook
- **THEN** `/healthz` still answers

#### Scenario: Health under full CPU load (acceptance check, task 8.4)
- **WHEN** every CPU core is saturated by a load generator
- **THEN** `/healthz` answers within 1 s
