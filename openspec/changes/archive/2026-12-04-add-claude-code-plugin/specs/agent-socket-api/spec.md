# Spec Delta: Agent Socket API

## ADDED Requirements

### Requirement: Session Routes
The socket SHALL serve `POST /sessions/hook` (record a hook event, reply 204) and `GET /sessions/{id}` (a session's status), with the same authentication and error shape as the other routes.

#### Scenario: Record then read (`session_routes_over_socket`)
- **WHEN** a client posts a `session_start` hook event to `POST /sessions/hook` and then reads `GET /sessions/{id}`
- **THEN** it gets the session's status with `turn: "idle"`

### Requirement: Events Stream Names a Session
`GET /events` SHALL accept an optional `session` query parameter; with it, the subscriber counts as a connected `wait` for that session. A bad `session` value SHALL get 422 `invalid_data` naming `session` before the stream starts. The stream SHALL send a keep-alive comment every 15 s, so a closed subscriber is noticed.

#### Scenario: Bad session on the stream (`events_with_bad_session_is_422`)
- **WHEN** a client opens `GET /events?session=--x`
- **THEN** it gets 422 `invalid_data` naming `session`, and no stream

#### Scenario: Stream without a session (`events_without_session_counts_for_none`)
- **WHEN** a client opens `GET /events` with no `session`
- **THEN** no session's status reports `waiting: true` because of it
