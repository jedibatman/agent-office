## MODIFIED Requirements

### Requirement: Socket Routes
The socket SHALL serve JSON routes with snake_case fields: `POST /pages`, `GET /pages`, `GET /pages/{id}`, `DELETE /pages/{id}`, `PATCH /pages/{id}/state?if_revision=`, `POST /answers`, `POST /answers/claim`, `/renew`, `/ack`, `/release`, `GET /answers/held?session=` (returns `{count, pages: [id]}`), `POST /pair-codes` (returns `{code, expires_ms}`, see `browser-access`), `POST /assets` (raw image bytes in, JSON out; see Asset Upload Route), `GET /events` (SSE of envelopes) and `GET /ping`.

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

## ADDED Requirements

### Requirement: Asset Upload Route
`POST /assets` on the socket SHALL take the body as the raw bytes of one image, whatever its `Content-Type`, apply page-store's Image Upload Checks, and Images Stored Once by Content, and reply 200 with `{asset, media_type, width, height, bytes, existing}`: `asset` the SHA-256 as 64 lowercase hexadecimal characters, `media_type` `image/png`, `image/jpeg` or `image/webp`.

#### Scenario: Upload over the socket (`asset_upload_over_socket_returns_its_id`)
- **WHEN** a 300 by 200 PNG is posted to `POST /assets` with the token, then posted again
- **THEN** both replies are 200 with the SHA-256 of the bytes, `image/png`, `300`, `200` and the byte count, the first with `existing: false` and the second with `existing: true`

### Requirement: Asset Upload Refusals
A body over 2 MiB SHALL get 413 `too_large: asset` before the store is called, and an empty body 422 `invalid_data: body`. The route SHALL need the peer check and token of every socket route, and SHALL be socket-only: loopback TCP answers it 404. Its logs SHALL hold the route, the asset id and the code only.

#### Scenario: Refusals (`asset_upload_refusals_over_socket`)
- **WHEN** `POST /assets` gets a body of 2 MiB plus one byte, an empty body, a GIF, or a PNG with no token, each body holding the marker text `ao-marker-7f3`
- **THEN** they get 413 `too_large: asset`, 422 `invalid_data: body`, 422 `invalid_data: body` and 401, nothing is stored, and the service log names `/assets` and each code but never holds `ao-marker-7f3`

#### Scenario: Socket only (`asset_upload_route_is_socket_only`)
- **WHEN** a paired browser posts a 1 KiB PNG to `POST /assets` and `POST /api/assets` on loopback TCP
- **THEN** both get 404 `not_found` and nothing is stored
