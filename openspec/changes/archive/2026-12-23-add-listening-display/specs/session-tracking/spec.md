## MODIFIED Requirements

### Requirement: Connected Waits Are Counted
A `GET /events?session=<id>` subscriber SHALL count as a connected `wait` for that session from when its stream starts until it disconnects. The count SHALL live only in the service's memory: a service restart starts it at zero, and a `wait` that reconnects counts again. The service SHALL also remember since when a session has had no connected wait: the moment its last one disconnected, or the service's start if none has connected since then.

#### Scenario: Subscriber connected (`waiting_counts_events_subscriber_with_session`)
- **WHEN** an `/events?session=` subscriber for a session is connected
- **THEN** the session's status has `waiting: true`

#### Scenario: Subscriber gone (`waiting_drops_when_subscriber_disconnects`)
- **WHEN** that subscriber disconnects (for example, `wait` exits because an answer is held)
- **THEN** the session's status has `waiting: false`

#### Scenario: Service restart (`waiting_is_zero_after_service_restart`)
- **WHEN** the service restarts while no `wait` has reconnected yet
- **THEN** the session's status has `waiting: false`

#### Scenario: Wait reconnects (`waiting_counts_again_after_wait_reconnects`)
- **WHEN** the service restarts while `agent-office wait` runs, and `wait` reconnects
- **THEN** the session's status has `waiting: true` again

#### Scenario: Since when nobody listens (`not_listening_since_is_last_drop_or_start`)
- **WHEN** session A has had no wait since the service started, B has one connected, and C had two that have both disconnected
- **THEN** A reads the service's start time, B reads null, and C reads the time its second wait disconnected
