## MODIFIED Requirements

### Requirement: Quiet Sessions Route
The socket SHALL serve `GET /quiet-sessions`, returning `{sessions: [...]}`: the store's quiet session candidates that have no connected `wait` at that moment and whose host isn't one the service wakes, in the store's order and with its fields. It SHALL have the same authentication and error shape as the other routes, and SHALL NOT be served on loopback TCP. Its log line SHALL carry the route (`quiet_sessions`) and the number of sessions (`sessions=n`) only.

#### Scenario: Listening sessions left out (`quiet_sessions_route_leaves_out_connected_waits`)
- **WHEN** two sessions own open pages, one has an `/events?session=` subscriber, and a client reads `GET /quiet-sessions`
- **THEN** only the other is returned, and both are once the subscriber disconnects

#### Scenario: Wait during the read (`quiet_sessions_route_counts_waits_after_the_read`)
- **WHEN** a session's `wait` connects while the route's store read is held up
- **THEN** that session is left out

#### Scenario: Socket only (`quiet_sessions_route_is_socket_only`)
- **WHEN** `GET /quiet-sessions` is called on the socket without the token, and `GET /quiet-sessions` and `GET /api/quiet-sessions` are called on loopback TCP by a paired browser
- **THEN** the first gets 401 `unauthorized`, the second the app shell with no session data, as any unknown address does, and the third 404 `not_found`

#### Scenario: Log line (`quiet_sessions_route_logs_a_count_only`)
- **WHEN** the route returns a session with a reference and a titled page
- **THEN** the log holds the route and the count, and neither the title, the reference nor the label

#### Scenario: Hosts that need no wait (`quiet_sessions_route_leaves_out_hosts_the_service_wakes`)
- **WHEN** a Claude Code session and a Codex session each own an open page with no `wait`
- **THEN** only the Claude Code session is returned

## ADDED Requirements

### Requirement: Inner Session Route
`POST /signals` SHALL take an optional `outer_session`; a signal without it means none, and a malformed one SHALL get 422 `invalid_data` naming it. The socket SHALL serve `GET /inner-session?a=&b=`, answering `{"inner": id}`, or `{"inner": null, "reason": "unknown" | "contradiction"}`, per session-tracking "Which of Two Sessions Is Inside". It SHALL change nothing, and SHALL NOT be served on loopback TCP.

#### Scenario: Recorded, then read (`inner_session_over_socket`)
- **WHEN** a signal for one session carries another's id as `outer_session`, that one has sent a signal too, and a client asks about the pair, then about two unknown ids, then with a bad id
- **THEN** it gets the first session, then null with `unknown`, then 422 naming `a` or `b`
