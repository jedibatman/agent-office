## ADDED Requirements

### Requirement: Quiet Sessions Command
`agent-office quiet-sessions` SHALL print one JSON line per quiet session, in the service's order: `{"id", "label", "turn", "last_hook_ms", "held", "pages", "send_to", "message", "reason"}`. It SHALL read the list and leave out the session it runs in; when any are left it SHALL read again after 5 s and print only the sessions in both reads, as the second gave them. With none it SHALL print nothing and exit 0. It SHALL send nothing and change nothing.

#### Scenario: Quiet session printed (`quiet_sessions_prints_one_line_each`)
- **WHEN** a session with a desktop id owns an open page and has no `wait`
- **THEN** one line names it, its page, its address in `send_to` and its `message`, with `reason` null

#### Scenario: Back within 5 s (`quiet_sessions_drops_one_that_starts_listening`)
- **WHEN** one of two quiet sessions connects a `wait` between the two reads
- **THEN** only the other is printed

#### Scenario: Nothing quiet (`quiet_sessions_prints_nothing_when_all_listen`)
- **WHEN** every session with an open page has a `wait` connected
- **THEN** it prints nothing and exits 0 after one read

#### Scenario: The caller (`quiet_sessions_leaves_out_the_caller`)
- **WHEN** the only quiet session is the one named by `CLAUDE_CODE_SESSION_ID`
- **THEN** it prints nothing after one read

#### Scenario: No session of its own (`quiet_sessions_runs_without_a_session_id`)
- **WHEN** it runs with no `CLAUDE_CODE_SESSION_ID` and one session is quiet
- **THEN** that session is printed and the exit code is 0

### Requirement: Quiet Sessions Needs Both Reads
When either read fails, `agent-office quiet-sessions` SHALL print no session and exit with the code any command gives for that failure.

#### Scenario: Service gone between the reads (`quiet_sessions_prints_nothing_when_the_second_read_fails`)
- **WHEN** the service stops after the first read found a quiet session
- **THEN** nothing is printed on stdout and the exit code is 4

### Requirement: Quiet Sessions Say When They Can't Be Messaged
A line SHALL have `send_to` and `message` null and a `reason` when the session can't be messaged: `no_address` when it has no `host_ref` or the agent-host binding gives no address for it, else `moved_on` when `ref_moved_on` is true. Otherwise `reason` SHALL be null and both others set.

#### Scenario: Reasons (`quiet_sessions_give_a_reason_without_an_address`)
- **WHEN** three quiet sessions have no reference, a reference not in the host's form, and one a later session also has
- **THEN** their reasons are `no_address`, `no_address` and `moved_on`, each with `send_to` and `message` null
