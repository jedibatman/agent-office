# Spec Delta: CLI

## ADDED Requirements

### Requirement: Wait Names Its Session
`agent-office wait` SHALL subscribe to `/events` with its session (`?session=`), so the service counts it as a connected `wait` for that session while it listens. Everything else about `wait` is unchanged.

#### Scenario: Counted while it waits (`wait_subscribes_with_its_session`)
- **WHEN** `wait` is running for a session
- **THEN** its `/events` request carries that session, and the session's status reports `waiting: true`
