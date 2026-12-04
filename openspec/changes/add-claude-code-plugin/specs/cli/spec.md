# Spec Delta: CLI

## ADDED Requirements

### Requirement: Wait Names Its Session
`agent-office wait` SHALL subscribe to `/events` with its session (`?session=`), so the service counts it as a connected `wait` for that session while it listens. Everything else about `wait` is unchanged.

#### Scenario: Counted while it waits (`wait_subscribes_with_its_session`)
- **WHEN** `wait` is running for a session
- **THEN** its `/events` request carries that session, and the session's status reports `waiting: true`

## MODIFIED Requirements

### Requirement: Context Discovery
The CLI SHALL take the session from `--session`, else `CLAUDE_CODE_SESSION_ID`, and exit 2 with "no session id" if neither is set. The folder SHALL be the current directory; the config dir `CLAUDE_CONFIG_DIR`, else `~/.claude`. Requests SHALL use the socket with the token file and a 10 s timeout. `hook` takes its session, folder and 3 s timeout from claude-code-plugin and always exits 0; the `/events` stream SHALL be exempt from that timeout.

#### Scenario: No session (`missing_session_exits_2`)
- **WHEN** a command that needs a session runs with neither `--session` nor `CLAUDE_CODE_SESSION_ID`
- **THEN** it exits 2 with "no session id"

### Requirement: Exit Codes and Output
Every command SHALL write JSON lines with snake_case fields on stdout and exit 0 on success, 1 on a service error (5xx) not covered by another code, 2 on a usage error, 3 when the service refuses (with `{code}` on stderr), and 4 when the service is unreachable. `hook` is exempt: it always exits 0 (see claude-code-plugin).

#### Scenario: Service error (`service_error_exits_1`)
- **WHEN** the service replies with a 5xx error
- **THEN** the command exits 1

#### Scenario: Refused request (`publish_create_only_conflict_exits_3_with_exists`)
- **WHEN** the service refuses a command's request
- **THEN** the command exits 3 and writes `{code}` on stderr

#### Scenario: Timeout may have applied (`timeout_says_the_request_may_have_been_applied`)
- **WHEN** a request gets no reply within 10 s because the store is busy
- **THEN** the command exits 4 with a detail saying there was no reply within 10 s and the request may still have been applied, and the queued request still commits

#### Scenario: Deep input (`deep_input_is_too_large`)
- **WHEN** `--data`, `--state`, `--patch` or `--anchor` input is nested 200 levels deep
- **THEN** the command exits 3 with `{"code": "too_large", "detail": "too_large: depth"}` and sends nothing

#### Scenario: Usage error lists choices (`invalid_type_exits_2_with_choices`)
- **WHEN** `publish` gets an unknown `--type`
- **THEN** it exits 2 and lists the valid types
