## MODIFIED Requirements

### Requirement: Context Discovery
The CLI SHALL take the session from `--session`, else from the variable of the agent host it runs under (see Which Host a Command Runs Under), and exit 2 with "no session id" if neither is set. The folder SHALL be the current directory; the records folder is that host's. Requests SHALL use the socket with the token file and a 10 s timeout, from which the `/events` stream SHALL be exempt. `hook` takes its session, folder and 3 s timeout from its host's plugin spec and always exits 0.

#### Scenario: No session (`missing_session_exits_2`)
- **WHEN** a command that needs a session runs with neither `--session` nor any host's session variable
- **THEN** it exits 2 with "no session id"

### Requirement: Session Id and Config Dir Checks
A session id that isn't 1 to 128 characters of `[A-Za-z0-9_-]`, or starts with `-`, SHALL exit 2 with "invalid session id" before any request. A relative records folder from the host's variable (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`) SHALL be made absolute from the current directory before it is sent.

#### Scenario: Bad session id (`bad_session_id_exits_2`)
- **WHEN** a command runs with `--session=--exec=evil`, a session id holding a line break or space, or such an id in the host's session variable
- **THEN** it exits 2 with "invalid session id" and sends nothing

#### Scenario: Relative config dir (`relative_config_dir_is_made_absolute`)
- **WHEN** `publish` runs with a relative `CLAUDE_CONFIG_DIR`
- **THEN** the session's recorded config dir is that path under the current directory

### Requirement: Wait Refuses When Nobody Attends
When the host says nobody attends the session and no `--timeout` is given, `wait` SHALL exit 3 before connecting, writing `{"code": "unattended", "detail"}` on stderr with a detail that says to take, act and end the turn. With `--timeout`, or when the host says nothing or anything else, it SHALL wait as usual. Claude Code says so with `CLAUDE_CODE_SESSION_ATTENDED` set to exactly `0`; Codex has no such sign.

#### Scenario: Unattended session (`wait_refuses_without_timeout_when_unattended`)
- **WHEN** `CLAUDE_CODE_SESSION_ATTENDED` is `0` and `wait` runs without `--timeout`
- **THEN** it exits 3 with code `unattended` on stderr and nothing on stdout, and the session shows no connected wait; with the service stopped it still exits 3, not 4

#### Scenario: A timed wait still runs (`wait_with_timeout_still_waits_when_unattended`)
- **WHEN** `CLAUDE_CODE_SESSION_ATTENDED` is `0` and `wait --timeout 1` runs
- **THEN** it times out as usual, printing `{"held": 0, "timed_out": true}`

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
- **WHEN** the only quiet session is the one named by a host's session variable
- **THEN** it prints nothing after one read

#### Scenario: No session of its own (`quiet_sessions_runs_without_a_session_id`)
- **WHEN** it runs with no host's session variable set and one session is quiet
- **THEN** that session is printed and the exit code is 0

### Requirement: Wait Command
`agent-office wait [--timeout SECS]` SHALL claim nothing. It SHALL subscribe, check the held count, and exit 0 printing `{"held": n}` once n > 0; with no `--timeout` it SHALL wait forever, unless a Wait Refuses requirement applies. On timeout it SHALL exit 0 printing `{"held": 0, "timed_out": true}` if the last held read on a live connection returned 0, or `{"timed_out": true}` if no held read has succeeded yet or it is reconnecting. It SHALL never mark anything taken.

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

### Requirement: Which Host a Command Runs Under
Commands that need a session SHALL take `--host <id>`. The host SHALL be the one `--host` names; else the one whose session variable equals `--session`; else the only one whose variable is set; else, with `--session`, Claude Code; else the one the service names (Two Hosts Present). An unknown `--host` SHALL exit 2 listing the known ones.

#### Scenario: One host (`caller_is_the_only_host_present`)
- **WHEN** `publish` runs with only Claude Code's session variable set, and then with only Codex's
- **THEN** the sessions' hosts are `claude-code` and `codex`, and the first request has no `host` field

#### Scenario: The flag settles it (`host_flag_picks_that_hosts_session`)
- **WHEN** both variables are set and `publish` runs with `--host codex`, then with `--host claude-code`
- **THEN** each page belongs to that host's session, with that host's records folder, and the service isn't asked which is inside

#### Scenario: A session given by hand (`session_flag_matches_its_host`)
- **WHEN** both variables are set and `take` and `publish` run with `--session` equal to the Codex id, and with an id neither names
- **THEN** none is refused; the first page's session is `codex` and the second's `claude-code`

### Requirement: Two Hosts Present
When several hosts' session variables are set and neither flag settles it, a command that needs a session SHALL ask the service which session is inside the other, and run as that one. When the service can't tell, the command SHALL exit 2, naming the hosts found and `--host`, and write and take nothing.

#### Scenario: Either way round (`both_hosts_present_picks_the_inner_session`)
- **WHEN** a Codex hook has run with Claude Code's session variable set, and each of `publish`, `take`, `answers`, `reply`, `thread`, `delete` and `wait --timeout 1` then runs with both set, and in another run the same the other way round
- **THEN** each acts for the Codex session in the first, and for the Claude Code session in the second

#### Scenario: No record (`both_hosts_present_is_refused_without_a_record`)
- **WHEN** the same commands run with both variables set and no hook ever heard, and with only one of the two sessions heard
- **THEN** each exits 2 naming `claude-code`, `codex` and `--host`, and nothing is written or taken

#### Scenario: Each names the other (`both_hosts_present_is_refused_when_records_contradict`)
- **WHEN** each session's last hook saw the other's id, and `publish` runs with both set; then the Codex session's next hook sees none, and it runs again
- **THEN** the first exits 2, and the second acts for the Claude Code session

### Requirement: Wait Refuses Where It Can't Wake
In a host the service wakes, `wait` without `--timeout` SHALL exit 3 before connecting, writing `{"code": "wait_not_needed", "detail"}` on stderr with a detail that says to end the turn and that agent-office wakes the session. With `--timeout` it SHALL wait as usual.

#### Scenario: In Codex (`wait_refuses_without_timeout_in_codex`)
- **WHEN** `wait` runs in Codex with no `--timeout`, with the service running and with it stopped, and then with `--timeout 1`
- **THEN** the first two exit 3 with `wait_not_needed` and the third times out as usual

### Requirement: Publish Says When Hooks Aren't Heard
After a publish from a host the service wakes, the CLI SHALL read the session's status. When its hooks have never been heard or its turn reads idle, it SHALL write `{"code": "hooks_not_heard", "detail"}` on stderr and still exit 0. A failed read SHALL say nothing.

#### Scenario: Not trusted (`publish_warns_when_codex_hooks_are_not_heard`)
- **WHEN** a Codex session that never sent a signal publishes, and one whose turn is busy does
- **THEN** both print the usual line and exit 0, and only the first writes `hooks_not_heard`, whose detail says that answers can't reach it until the owner trusts the hooks, where to do that, and to use `take` until then

#### Scenario: Heard before (`publish_is_softer_once_hooks_were_heard`)
- **WHEN** a Codex session publishes whose last signal was `stop_idle`, and one whose busy turn was last heard 31 minutes ago
- **THEN** each writes `hooks_not_heard` with a detail that says the hooks may have stopped, names two harmless causes (a command of over 30 minutes, a helper agent whose parent has stopped) and doesn't say they aren't trusted

#### Scenario: Claude Code (`publish_never_warns_in_claude_code`)
- **WHEN** a Claude Code session that never sent a signal publishes
- **THEN** stderr is empty and only the publish request is sent

### Requirement: Take Stays Within What the Host Shows
In a host that cuts long command output, `take` SHALL print at most 9,000 bytes unless stdout is a regular file: whole lines from the first answer on, with the rest released and `{"code": "more_held", "detail"}` on stderr. When the first line alone is longer, it SHALL take nothing and exit 3 with `answer_too_long` and a detail that gives the command writing to a file. Codex is such a host; Claude Code is not.

#### Scenario: Several answers (`take_in_codex_stops_before_its_limit`)
- **WHEN** three answers whose lines are 4,000 bytes each are held and `take --host codex` writes to a pipe, twice
- **THEN** the first prints two whole lines and writes `more_held`, the third answer is Held, and the second prints it

#### Scenario: The reader goes away (`take_in_codex_releases_when_stdout_closes_halfway`)
- **WHEN** three answers whose lines are 4,450 bytes each are held, and stdout closes after some of the output of `take --host codex`
- **THEN** it exits 1 and all three are Held

#### Scenario: One long answer (`take_in_codex_sends_a_long_answer_to_a_file`)
- **WHEN** an answer whose line is 30,000 bytes is held and `take --host codex` writes to a pipe, then to a file
- **THEN** the first prints nothing, exits 3 with `answer_too_long` and leaves it Held, and the second writes it whole and it is Taken

#### Scenario: Claude Code (`take_in_claude_code_has_no_limit`)
- **WHEN** the same long answer is held for a Claude Code session and `take` writes to a pipe
- **THEN** it is printed whole and Taken

### Requirement: No Unattended Request Where It Can't Run
`publish --request-unattended` in a host whose sessions can't be reopened SHALL exit 2 saying so, and send nothing.

#### Scenario: In Codex (`request_unattended_is_refused_in_codex`)
- **WHEN** a Codex session publishes with `--request-unattended`
- **THEN** it exits 2, and the page doesn't exist
