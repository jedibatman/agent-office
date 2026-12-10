## ADDED Requirements

### Requirement: Reply Route
Besides the routes in "Socket Routes", the socket SHALL serve `POST /pages/{id}/replies` with the body `{session, to, client_id, text}`, with the same authentication and error shape. It SHALL store the session's reply under the `answers` reply rules and answer `{id, thread}`. It SHALL log one INFO line with the route, the page id and the reply id, and a refusal the route, page id and code, never the text.

#### Scenario: Reply then read (`reply_over_socket`)
- **WHEN** the owning session posts a reply to a person-made message, then posts it again with the same client id
- **THEN** both get 200 with the same `{id, thread}`, and the browser's page read lists one reply

#### Scenario: Reply logs ids only (`reply_logs_ids_and_codes_only`)
- **WHEN** a reply holding a unique marker is stored, and another is refused
- **THEN** the log names the route, page id and reply id for the first and the route, page id and code for the second, and holds no marker

### Requirement: Reply Route Errors
The reply route SHALL refuse, storing nothing: an undecodable page id or a bad `session` with 422 `invalid_data` naming `id` or `session`; a missing or unknown body field with 422 `invalid_data`; a bad client id, target or text with 422 `invalid_data` naming `client_id`, `to` or `text`; text over 4,000 characters with 413 `too_large`; an unknown page with 404 `not_found`; another session's page with 409 `not_owner`; a reused client id with 409 `client_id_reused`.

#### Scenario: Refusals over the socket (`reply_refusals_over_socket`)
- **WHEN** replies are posted with `session: "--x"`, an extra field, `to` naming a Submit, blank text, 4,001 characters, an unknown page, another session's page, and a used client id with other text
- **THEN** they get 422 naming `session`, 422 `invalid_data`, 422 naming `to`, 422 naming `text`, 413 `too_large`, 404 `not_found`, 409 `not_owner` and 409 `client_id_reused`

### Requirement: Thread Route
The socket SHALL serve `GET /pages/{id}/threads/{answer}?session=`, answering `{thread, entries}` per answers "Reading a Thread", read-only and sending no event. Refusals, 422 `invalid_data` unless noted: a missing or bad `session` (naming `session`); an undecodable page id or answer id (naming `id` or `answer`); an answer with no thread (naming `answer`); an unknown page 404 `not_found`; another session's page 409 `not_owner`. It SHALL log the route, page id and entry count only.

#### Scenario: Read over the socket (`thread_over_socket`)
- **WHEN** the owning session reads a thread with two replies, then another session reads it, then the owner reads one for a Submit's id
- **THEN** the first gets `{thread, entries}` with three entries in order, the second 409 `not_owner`, and the third 422 naming `answer`, and no event is sent
