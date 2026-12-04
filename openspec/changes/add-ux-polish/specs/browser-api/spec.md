# Spec Delta: Browser API

## MODIFIED Requirements

### Requirement: Page List With Waiting on You
`GET /api/pages` SHALL return `{boot, seq, pages, waiting, sessions}`: M1's snapshot (position and page summaries), the ids from M1's Waiting on You query, and `sessions`, an object keyed by session id holding the owner status (`label`, `turn`, `last_hook_ms`, `run_open`) of every session that owns a listed page, all read in one store call. No session's folder or config dir SHALL be in the reply.

#### Scenario: List and waiting together (`api_pages_lists_summaries_and_waiting_in_one_read`)
- **WHEN** two question pages exist, one answered by a person and one not, plus a work page
- **THEN** `pages` lists all three and `waiting` holds only the unanswered question page, with one `(boot, seq)` for both

#### Scenario: Owners listed without folders (`api_pages_includes_owner_sessions`)
- **WHEN** sessions A (busy, folder `/u/repos/alpha`) and B (idle) each own a page
- **THEN** `sessions` has exactly A and B, A with `label: "alpha"` and `turn: "busy"`, B with `turn: "idle"`, and the reply contains neither folder

## ADDED Requirements

### Requirement: Page Owner Status
`GET /api/pages/{id}` SHALL also return `owner`: the owner status of the page's session as in `GET /api/pages`, read in the same store call as the page. No folder or config dir SHALL be in the reply.

#### Scenario: Owner on the page (`api_page_includes_owner`)
- **WHEN** a page whose session is busy, with folder `/u/repos/alpha`, is read
- **THEN** `owner` is `{label: "alpha", turn: "busy", last_hook_ms, run_open: false}` and the reply doesn't contain the folder

### Requirement: Pin Route
`PUT /api/pages/{id}/pin` with `{pinned: bool}` SHALL pin or unpin the page under the `page-store` "Pins" rule and reply `{id, pinned_ms}`, behind the same Host, Origin, header and cookie checks as every `/api` route. A missing `pinned` or any other body field SHALL get 422 `invalid_data`; an unknown page SHALL get 404 `not_found`. A pin SHALL log the route, the page id and whether it pinned, and nothing of the page's content.

#### Scenario: Pin and unpin (`api_pin_and_unpin_page`)
- **WHEN** a paired browser sends `{pinned: true}`, then `{pinned: false}`
- **THEN** the first reply has a `pinned_ms` and the second `pinned_ms: null`, and `GET /api/pages` follows each

#### Scenario: Bad requests (`api_pin_refuses_bad_body_and_unknown_page`)
- **WHEN** a pin is sent with `{}`, with `{pinned: true, x: 1}`, and for an id with no page
- **THEN** they get 422, 422 and 404 `not_found`, and nothing is pinned

#### Scenario: Log holds no content (`api_pin_logs_route_and_page_only`)
- **WHEN** a page titled with a unique marker is pinned
- **THEN** the log has one INFO line naming the route, the page id and `pinned=true`, and doesn't contain the marker

#### Scenario: Guards apply (`api_pin_needs_cookie_header_and_origin`)
- **WHEN** a pin is sent without a cookie, without `X-Agent-Office: 1`, or with a foreign `Origin`
- **THEN** it gets 401, 403 and 403, and the page is not pinned
