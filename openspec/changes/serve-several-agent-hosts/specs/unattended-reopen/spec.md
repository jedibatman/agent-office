## ADDED Requirements

### Requirement: A Run Uses Its Session's Host
The runner SHALL ask the binding of the session's own host for the program, the liveness check, the record's age, the delivery text and the command. A session whose host isn't built in SHALL be held back with reason `no_host` and rechecked after 30 s, its answers still Held. At start, a leftover run SHALL be recognised by its session's host; with no such host, its process SHALL be left alone and the run closed as usual.

#### Scenario: Two hosts (`runner_asks_the_sessions_own_host`)
- **WHEN** an eligible answer is held for a session of each of two fake hosts, and only the second host says its session is closed
- **THEN** one run starts, for the second session, with the second host's program and delivery text

#### Scenario: Unknown host (`runner_holds_back_an_unknown_host`)
- **WHEN** an eligible answer is held for a session whose host isn't built in
- **THEN** no run starts, the log names `no_host`, and the answer is still Held

#### Scenario: Leftover run (`orphans_are_recognised_by_their_own_host`)
- **WHEN** two runs are left open, each with a live process, and only the first one's host says the process is its resume of the session
- **THEN** only the first process is ended, and both runs are closed
