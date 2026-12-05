## MODIFIED Requirements

### Requirement: Wait Command
`agent-office wait [--timeout SECS]` SHALL claim nothing. It SHALL subscribe, check the held count, and exit 0 printing `{"held": n}` once n > 0; with no `--timeout` it SHALL wait forever, except as Wait Refuses When Nobody Attends says. On timeout it SHALL exit 0 printing `{"held": 0, "timed_out": true}` if the last held read on a live connection returned 0, or `{"timed_out": true}` if no held read has succeeded yet or it is reconnecting. It SHALL never mark anything taken.

#### Scenario: Already held (`wait_returns_immediately_when_already_held`)
- **WHEN** answers are already held when `wait` starts
- **THEN** it exits 0 at once printing the held count

#### Scenario: New answer (`wait_returns_on_new_answer`)
- **WHEN** an answer becomes held while `wait` runs
- **THEN** it exits 0 printing `{"held": 1}`

#### Scenario: Timeout (`wait_times_out_quietly`)
- **WHEN** no answer is held before the timeout
- **THEN** it exits 0 printing `{"held": 0, "timed_out": true}`

#### Scenario: Timeout while reconnecting (`wait_timeout_during_reconnect_omits_held`)
- **WHEN** the service is killed while `wait` waits, and the timeout fires while it is reconnecting
- **THEN** it exits 0 printing `{"timed_out": true}`, without `held`

#### Scenario: Timeout before any held read (`wait_timeout_before_any_held_read_omits_held`)
- **WHEN** the timeout fires while the first held read is still waiting on a busy store
- **THEN** it exits 0 printing `{"timed_out": true}`, without `held`

#### Scenario: Does not claim (`wait_does_not_claim`)
- **WHEN** `wait` returns because answers are held
- **THEN** those answers are still Held

## ADDED Requirements

### Requirement: Wait Refuses When Nobody Attends
When `CLAUDE_CODE_SESSION_ATTENDED` is exactly `0` (a session nobody attends, such as `claude -p`) and no `--timeout` is given, `wait` SHALL exit 3 before connecting, writing `{"code": "unattended", "detail"}` on stderr with a detail that says to take, act and end the turn. With `--timeout`, or with the variable unset or any other value, it SHALL wait as usual.

#### Scenario: Unattended session (`wait_refuses_without_timeout_when_unattended`)
- **WHEN** `CLAUDE_CODE_SESSION_ATTENDED` is `0` and `wait` runs without `--timeout`
- **THEN** it exits 3 with code `unattended` on stderr and nothing on stdout, and the session shows no connected wait; with the service stopped it still exits 3, not 4

#### Scenario: A timed wait still runs (`wait_with_timeout_still_waits_when_unattended`)
- **WHEN** `CLAUDE_CODE_SESSION_ATTENDED` is `0` and `wait --timeout 1` runs
- **THEN** it times out as usual, printing `{"held": 0, "timed_out": true}`
