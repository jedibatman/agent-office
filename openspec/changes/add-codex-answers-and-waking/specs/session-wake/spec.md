## ADDED Requirements

### Requirement: Nudge an Idle Open Codex Session
When an answer is held for a session whose host is woken by a nudge, the service SHALL run that host's nudge command once, if the session has sent a signal, its stored turn is idle, its last signal is at least 3 s old, it has no open run, and its host says it is open. It SHALL look when an answer becomes held, when a session's turn ends and at start. Decision record 0003 names the mechanism for Codex.

#### Scenario: Idle and open (`held_answer_nudges_an_idle_open_session`)
- **WHEN** an answer is held for an idle, open Codex session, with a fake `codex` that records its arguments
- **THEN** the fake runs once within 5 s with `queue --thread <session> --message <fixed text>`

#### Scenario: Landed as the turn ended (`answer_after_stops_claim_is_nudged`)
- **WHEN** an answer becomes held after the Stop hook claimed and before it recorded `stop_idle`
- **THEN** no nudge runs before the turn is idle, and one runs after

#### Scenario: Real session (manual: task 8.3)
- **WHEN** the owner answers a page of an idle Codex session, in the CLI and in the desktop app
- **THEN** its turn starts within 15 s, with the answer in it, 10 times out of 10 in each

### Requirement: No Nudge Into a Turn
The service SHALL NOT nudge a session whose stored turn is busy, however old its last signal is, nor one whose last turn was interrupted, until another signal sets its turn.

#### Scenario: Busy (`busy_session_is_never_nudged`)
- **WHEN** an answer is held for an open session whose last signal was a `step` 1 minute ago, and for one whose last was 40 minutes ago
- **THEN** no nudge runs for either

#### Scenario: Interrupted (`interrupted_session_is_not_nudged`)
- **WHEN** an open session's turn is interrupted and an answer is then held, and later its next turn ends with a new answer held
- **THEN** no nudge runs at first, and one runs after that turn

### Requirement: No Nudge to a Session That Isn't Open
A session that is closed, or whose host can't tell, SHALL NOT be nudged. Its answers SHALL stay held, and it SHALL be checked again every 30 s while they are, so one opened later is nudged then.

#### Scenario: Closed, then opened (`closed_session_is_nudged_once_opened`)
- **WHEN** an answer is held for an idle session whose lock isn't held, and the lock is then taken
- **THEN** no nudge runs while it is free, and one runs after

#### Scenario: Can't tell (`unknown_liveness_never_nudges`)
- **WHEN** the lock folder is missing or can't be read
- **THEN** no nudge runs, and the log names `no_session_records` or `liveness_unknown`

### Requirement: One Nudge per Waiting Batch
An answer SHALL cause at most one nudge. While a nudge is out, meaning it was sent less than 2 minutes ago and the session has sent no signal since, no other SHALL run. The nudge SHALL be recorded before the command starts, so a crash never sends a second one.

#### Scenario: Several answers (`answers_in_a_row_share_one_nudge`)
- **WHEN** three answers become held 1 s apart for an idle open session
- **THEN** one nudge runs

#### Scenario: Left behind (`answers_left_after_a_nudge_are_not_nudged_again`)
- **WHEN** a nudged session runs a turn and ends it with the same answer still held
- **THEN** no nudge runs for that answer, and one runs for the next new answer

#### Scenario: Restart (`restart_does_not_repeat_a_nudge`)
- **WHEN** the service restarts after a nudge, with the answer still held
- **THEN** no nudge runs for it

#### Scenario: A lost nudge (`a_new_answer_after_two_minutes_nudges_again`)
- **WHEN** a nudged session sends no signal and a new answer is held 1 minute after the nudge
- **THEN** no nudge runs before 2 minutes have passed, and one runs within 30 s after

### Requirement: A Hook That Delivered First Wins
A nudge SHALL claim nothing. The service SHALL check again that an answer is still held, in the same transaction that records the nudge.

#### Scenario: Delivered in between (`no_nudge_once_a_hook_has_claimed`)
- **WHEN** a hook claims the only held answer after the service picked the session and before it records the nudge
- **THEN** no command runs and nothing is recorded

### Requirement: A Nudge Carries No Content
The message SHALL be one fixed text, the same for every session. No answer, title, page id or label SHALL be in it, in the command's arguments or environment, or in the log.

#### Scenario: Nothing leaks (`nudge_carries_no_answer_text`)
- **WHEN** a nudge runs for an answer and a page with known words in them
- **THEN** the arguments, the environment and the log hold none of them, and the message equals the fixed text

### Requirement: The Nudge Command Is Contained
The command SHALL run without a shell, in its own process group, with no input and its output thrown away, in the user's home folder, with the session's recorded `PATH`. It SHALL be killed after 20 s, which counts as sent. A session id that isn't a UUID SHALL never reach it. Nudges SHALL run one at a time, none while an update holds new runs.

#### Scenario: Exact command (`nudge_uses_exact_argv_and_env`)
- **WHEN** nudges run for a session with the default records folder and one with another
- **THEN** the arguments, folder and `PATH` are as above, `CODEX_HOME` is set only for the second, and no session variable of any host is set

#### Scenario: It hangs (`hanging_nudge_is_killed_and_not_retried`)
- **WHEN** the command and a child of its own don't exit
- **THEN** both are gone soon after 20 s, the log names `nudge_timeout`, and it isn't run again for that answer

#### Scenario: Not a UUID (`nudge_refuses_an_id_that_is_not_a_uuid`)
- **WHEN** the session id is `my-session`, which Codex would take as a session's name
- **THEN** no command runs and the log names `bad_session_id`

### Requirement: A Nudge That Fails
When the program is missing, the session SHALL be held back as `no_program` and checked again after 30 s. When the command can't start or exits with an error, its record SHALL be taken back and it SHALL be tried again after 30 s, three times in all, then left. The answers SHALL stay held throughout.

#### Scenario: Fails, then works (`failed_nudge_is_retried_up_to_three_times`)
- **WHEN** the command exits 1 once and then 0, and in another run always exits 1
- **THEN** it runs twice in the first and three times in the second, and the answer is still Held

#### Scenario: Not installed (`missing_program_holds_the_nudge_back`)
- **WHEN** no `codex` is found
- **THEN** nothing runs, the log names `no_program`, pages and answers work as usual, and the answer reads as stuck after 2 minutes

### Requirement: A Stuck Answer Shows
For a session woken by a nudge, an answer SHALL be stuck when the turn reads idle, no run is open and 2 minutes have passed since the latest of: when its oldest Held answer was made, its last nudge, its last signal. The stuck time SHALL be the latest of those three. It SHALL come from stored data alone. When a session's answer gets stuck the service SHALL send one `ListeningChanged` for it within 30 s.

#### Scenario: The turn's end was lost (`lost_stop_reads_not_listening`)
- **WHEN** an open session has an answer held and a stored busy turn whose last signal was 31 minutes ago, and the service starts
- **THEN** no nudge runs, and its page's owner has a `not_listening_since_ms`

#### Scenario: The nudge timed out (`timed_out_nudge_reads_not_listening`)
- **WHEN** a nudge is killed at its time limit, no signal follows, and the service restarts
- **THEN** `not_listening_since_ms` is null until 2 minutes after the nudge and set from then on, one `ListeningChanged` is sent, and no second nudge runs

#### Scenario: The turn left the answer (`answer_left_by_a_nudged_turn_reads_not_listening`)
- **WHEN** a nudged session runs a turn and ends it with the answer still Held
- **THEN** `not_listening_since_ms` is set 2 minutes after the turn's last signal, and null again once the answer is Taken

### Requirement: Claude Code Is Never Nudged
A session of a host that wakes itself with a wait SHALL never be nudged.

#### Scenario: Side by side (`only_nudged_hosts_are_nudged`)
- **WHEN** answers are held for an idle Claude Code session and an idle open Codex session
- **THEN** one nudge runs, for the Codex session, and the Claude Code session's `wait` exits as today
