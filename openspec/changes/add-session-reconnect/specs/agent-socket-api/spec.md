## ADDED Requirements

### Requirement: Quiet Sessions Route
The socket SHALL serve `GET /quiet-sessions`, returning `{sessions: [...]}`: the store's quiet session candidates that have no connected `wait` at that moment, in the store's order and with its fields. It SHALL have the same authentication and error shape as the other routes, and SHALL NOT be served on loopback TCP. Its log line SHALL carry the route and the number of sessions only.

#### Scenario: Listening sessions left out (`quiet_sessions_route_leaves_out_connected_waits`)
- **WHEN** two sessions own open pages, one has an `/events?session=` subscriber, and a client reads `GET /quiet-sessions`
- **THEN** only the other is returned, and both are once the subscriber disconnects

#### Scenario: Socket only (`quiet_sessions_route_is_socket_only`)
- **WHEN** `GET /quiet-sessions` is called on the socket without the token, and on loopback TCP
- **THEN** the first gets 401 `unauthorized` and the second 404 `not_found`

#### Scenario: Log line (`quiet_sessions_route_logs_a_count_only`)
- **WHEN** the route returns a session with a reference and a titled page
- **THEN** the log holds the route and the count, and neither the title, the reference nor the label
