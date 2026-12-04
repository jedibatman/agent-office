# Spec Delta: Agent Socket API

## MODIFIED Requirements

### Requirement: Session Routes
The socket SHALL serve `POST /sessions/hook` (record a hook event with `{session, folder, config_dir, event, source?, path?}`, reply 204) and `GET /sessions/{id}` (a session's status, including `run_open`), with the same authentication and error shape as the other routes.

#### Scenario: Record then read (`session_routes_over_socket`)
- **WHEN** a client posts a `session_start` hook event with a `path` to `POST /sessions/hook` and then reads `GET /sessions/{id}`
- **THEN** it gets the session's status with `turn: "idle"` and `run_open: false`
