# session-wake Specification

## Purpose

How a held answer reaches an agent session that is idle but still open: in Claude Code through a background `wait` that the agent keeps running (decision 0001), in Codex through one command that the service runs (decision 0003).

## Requirements

### Requirement: Wake an Idle Open Session When a Mechanism Is Chosen
A host's sessions SHALL be woken in one of two ways, named by its binding and a decision record: by a command the service runs, or by a command the agent keeps running. A held answer SHALL reach an idle, open session that way: in Claude Code by a background `wait` (0001), in under 5 s in the desktop app's Code tab; in Codex by a command the service runs (0003), in under 15 s.

#### Scenario: Idle Code-tab session is woken (manual: M3 task 5.2)
- **WHEN** decision record 0001 names a mechanism and an answer is held for a session that is open in the Code tab and idle
- **THEN** the session receives the answer in under 5 s without you sending a message

#### Scenario: Reliability bar for choosing a mechanism
- **WHEN** a candidate mechanism is tried 20 times in a row against an idle open Code-tab session
- **THEN** it qualifies only if every one of the 20 deliveries arrives in under 5 s

### Requirement: Waking Never Takes or Loses an Answer
A wake mechanism SHALL NOT mark an answer taken before the agent has actually read it, and SHALL NOT compete with the hooks for the same answer. An answer whose session closes before the wake SHALL remain held.

#### Scenario: Session closes before the wake (`killed_wait_leaves_answer_held`)
- **WHEN** a background wait or other wake is pending and the session closes first
- **THEN** the answer is still held afterwards

#### Scenario: Wake and hooks do not both take an answer (`hook_and_take_race_delivers_each_answer_once`)
- **WHEN** the wake fires while a hook is also delivering held answers
- **THEN** each answer is taken exactly once

### Requirement: Session Identity From Claude Code
In Claude Code, agent-office SHALL identify the asking session by Claude Code's own `CLAUDE_CODE_SESSION_ID`, available to hooks and to Bash, without an add-on. Hooks read the stdin `session_id` first, which decision 0001 found always equal to it. M0 records whether the id stays the same across `--resume`, `/clear` and compaction, and M3 follows that record.

#### Scenario: Hooks and Bash see the session id (manual: decision 0001)
- **WHEN** a hook or a Bash command runs in a Code-tab or terminal session
- **THEN** `CLAUDE_CODE_SESSION_ID` is set and names that session

### Requirement: Hook Delivery Points Follow the Decision Record
Decision record 0001 shows all four hooks fire and their injected text reaches the model in the Code tab and the terminal. agent-office SHALL deliver held answers through UserPromptSubmit, PostToolUse and Stop in both places. SessionStart SHALL take none: it registers the session and gives advice (see `claude-code-plugin`), because the agent can act on answers only once a turn runs.

#### Scenario: Running turn (`post_tool_use_delivers_held_as_context`)
- **WHEN** an answer is held while a turn runs
- **THEN** the next UserPromptSubmit, PostToolUse or Stop hook delivers it, and the model sees it

#### Scenario: Session start (`session_start_records_and_takes_nothing`)
- **WHEN** a session with held answers starts or resumes
- **THEN** SessionStart takes nothing and says how many are held

### Requirement: The Service Wakes an Idle Open Session
When an answer is held for a session whose host the service wakes, the service SHALL run that host's wake command once, if the session has sent a signal, its stored turn is idle, its last signal is at least 3 s old, it has no open run, and its host says it is open. It SHALL look when an answer becomes held, when a session's turn ends and at start. Decision record 0003 names Codex's command.

#### Scenario: Idle and open (`held_answer_wakes_an_idle_open_session`)
- **WHEN** an answer is held for an idle, open Codex session, with a fake `codex` that records its arguments
- **THEN** the fake runs once within 5 s with `queue --thread <session> --message <fixed text>`

#### Scenario: Landed as the turn ended (`answer_after_stops_claim_is_woken`)
- **WHEN** an answer becomes held after the Stop hook claimed and before it recorded `stop_idle`
- **THEN** no wake runs before the turn is idle, and one runs after

#### Scenario: Real session (manual: task 8.3)
- **WHEN** the owner answers a page of an idle Codex session, in the CLI and in the desktop app
- **THEN** its turn starts within 15 s, with the answer in it, 10 times out of 10 in each

### Requirement: No Wake Into a Turn
The service SHALL NOT wake a session whose stored turn is busy, however old its last signal is, nor one whose last turn was interrupted, until another signal sets its turn.

#### Scenario: Busy (`busy_session_is_never_woken`)
- **WHEN** an answer is held for an open session whose last signal was a `step` 1 minute ago, and for one whose last was 40 minutes ago
- **THEN** no wake runs for either

#### Scenario: Interrupted (`interrupted_session_is_not_woken`)
- **WHEN** an open session's turn is interrupted and an answer is then held, and later its next turn ends with a new answer held
- **THEN** no wake runs at first, and one runs after that turn

### Requirement: No Wake to a Session That Isn't Open
A session that is closed, or whose host can't tell, SHALL NOT be woken. Its answers SHALL stay held, and it SHALL be checked again every 30 s while they are, so one opened later is woken then.

#### Scenario: Closed, then opened (`closed_session_is_woken_once_opened`)
- **WHEN** an answer is held for an idle session whose lock isn't held, and the lock is then taken
- **THEN** no wake runs while it is free, and one runs after

#### Scenario: Can't tell (`unknown_liveness_never_wakes`)
- **WHEN** the lock folder is missing or can't be read
- **THEN** no wake runs, and the log names `no_session_records` or `liveness_unknown`

### Requirement: One Wake per Waiting Batch
An answer SHALL cause at most one wake of the session it was made for, and one more each time a session takes over its page. A wake whose command failed doesn't count (A Wake That Fails). While a wake is out, meaning it was sent less than 2 minutes ago and the session has sent no signal since, no other SHALL run. The wake SHALL be recorded before the command starts, so a crash never sends a second one.

#### Scenario: Several answers (`answers_in_a_row_share_one_wake`)
- **WHEN** three answers become held 1 s apart for an idle open session
- **THEN** one wake runs

#### Scenario: Left behind (`answers_left_after_a_wake_are_not_woken_again`)
- **WHEN** a woken session runs a turn and ends it with the same answer still held
- **THEN** no wake runs for that answer, and one runs for the next new answer

#### Scenario: Restart (`restart_does_not_repeat_a_wake`)
- **WHEN** the service restarts after a wake, with the answer still held
- **THEN** no wake runs for it

#### Scenario: A lost wake (`a_new_answer_after_two_minutes_wakes_again`)
- **WHEN** a woken session sends no signal and a new answer is held 1 minute after the wake
- **THEN** no wake runs before 2 minutes have passed, and one runs within 30 s after

### Requirement: Each Answer Records Its Wake
A wake SHALL be recorded on every answer it covers: those held for the session at that moment that no wake has covered. Only an answer with no such mark SHALL cause a wake. Taking back a wake that was never sent SHALL clear its marks and no other's. What the clock says SHALL NOT decide which answers are due.

#### Scenario: Two at once (`begin_wake_from_two_threads_records_one`)
- **WHEN** two connections record a wake for the same session at the same moment
- **THEN** exactly one of them succeeds

#### Scenario: Taken back (`cancel_wake_restores_the_earlier_time`)
- **WHEN** a second wake covers a newer answer and is taken back
- **THEN** only the newer answer is due again

#### Scenario: The clock steps (`a_clock_that_steps_neither_repeats_nor_loses_a_wake`)
- **WHEN** the clock steps by 1 minute or 1 hour, back or forward, before a wake and again after it
- **THEN** the first answer causes one wake and no second, and an answer made after the wake gets its own in under 4 minutes

### Requirement: Claims and Takeovers Keep the Count of Wakes
An answer whose claim ends without delivery SHALL keep the mark it had, so it is due a wake only if none has covered it. When another session takes over a page, the marks on its answers SHALL be cleared, because the new owner was never woken for them.

#### Scenario: A hook dies with an answer (`an_answer_whose_claim_ends_after_a_wake_gets_its_own`)
- **WHEN** an answer is claimed, a wake goes out for a newer one, and the first one's lease then ends
- **THEN** it is due one wake, and no other when that turn's claim ends the same way

#### Scenario: Taken over (`a_takeover_makes_the_answers_due_for_the_new_owner`)
- **WHEN** a session that was already woken takes over a page with an older held answer and an older claimed one
- **THEN** the held one is due for the new owner, and the claimed one once its lease ends

### Requirement: A Hook That Delivered First Wins
A wake SHALL claim nothing. The service SHALL check again that an answer is still held, in the same transaction that records the wake.

#### Scenario: Delivered in between (`no_wake_once_a_hook_has_claimed`)
- **WHEN** a hook claims the only held answer after the service picked the session and before it records the wake
- **THEN** no command runs and nothing is recorded

### Requirement: A Wake Carries No Content
The message SHALL be one fixed text, the same for every session. No answer, title, page id or label SHALL be in it, in the command's arguments or environment, or in the log.

#### Scenario: Nothing leaks (`wake_carries_no_answer_text`, `the_loop_adds_nothing_to_the_hosts_command`)
- **WHEN** a wake runs for an answer and a page with known words in them
- **THEN** the arguments and the log hold none of them, nothing but the host's command sets a variable, and the message equals the fixed text

### Requirement: The Wake Command Is Contained
The command SHALL run without a shell, in its own process group, with no input and its output thrown away, in the user's home folder, with a `PATH` the service fixes. It SHALL be killed after 20 s, which counts as sent, and so does a command that a signal ended. No session variable of any host SHALL be set for it. A session id its host refuses SHALL never reach it. Wakes SHALL run one at a time, none while an update holds new runs.

#### Scenario: Where it runs (`wake_runs_in_the_home_folder_with_a_fixed_path`)
- **WHEN** a wake runs, with a fake program that records its folder and those variables, from a service that has both hosts' session variables and `CODEX_HOME` set
- **THEN** the folder is the user's home, `PATH` is the fixed one and not the session's, and none of those variables is set

#### Scenario: What it prints (`wake_output_is_thrown_away`)
- **WHEN** the command prints a known word on its output and another on its errors
- **THEN** the service's log holds neither

#### Scenario: It hangs (`hanging_wake_is_killed_and_not_retried`)
- **WHEN** the command and a child of its own don't exit
- **THEN** both are gone soon after 20 s, the log names `wake_timeout`, and it isn't run again for that answer

### Requirement: A Report Never Chooses What Runs
Nothing that a signal or a page reported SHALL choose a wake's program, its `PATH` or the folder it takes its settings from, since a sandboxed agent can send a signal for any session.

#### Scenario: A planted program (`wake_never_runs_a_program_from_a_reported_path`)
- **WHEN** a signal over the socket reports a `PATH` whose first folder holds a planted `codex`, and an answer is then held
- **THEN** the planted program never runs, and the one in the usual place does

### Requirement: An Ordinary Stop Begins No Wake
Once the service is told to stop, by a signal or by an update's restart, it SHALL begin no wake. One that is recorded and whose command hasn't started SHALL be taken back before the service exits. A crash at that point SHALL stay undetected: the answers then wait for the session's next hook or the next new answer.

#### Scenario: Not begun (`a_stop_begins_no_wake`)
- **WHEN** the service is told to stop after it picked a session and before it records the wake
- **THEN** no command runs and nothing is recorded

#### Scenario: Begun, not started (`a_stop_takes_back_a_wake_not_started`)
- **WHEN** the service is told to stop while a wake is being recorded
- **THEN** no command runs, and the session is due a wake again when the service has exited

### Requirement: A Wake Running at a Stop Counts as Sent
A wake whose command is running when the service is told to stop SHALL count as sent. The command SHALL get 2 s to end. An error in that time SHALL be handled as for any wake that fails. One still running then SHALL be killed with its process group. This wait SHALL NOT come on top of the wait for unattended runs.

#### Scenario: Ends by itself (`a_stop_counts_a_running_wake_as_sent`)
- **WHEN** the service is told to stop while the command runs, and the command then ends without an error
- **THEN** the service exits after it, and the next start runs no wake for that answer

#### Scenario: Ends with an error (`a_stop_takes_back_a_running_wake_that_fails`)
- **WHEN** the service is told to stop while the command runs, and the command then ends with an error
- **THEN** the next start runs it again

#### Scenario: Hangs (`a_stop_ends_a_hanging_wake`)
- **WHEN** the service is told to stop while the command and a child of its own hang
- **THEN** both are gone soon after 2 s, the service exits, and the next start runs no wake for that answer

### Requirement: A Wake That Fails
When the program is missing, the session SHALL be held back as `no_program` and checked again after 30 s. When the command can't start or exits with an error, its record SHALL be taken back and it SHALL be tried again after 30 s, three times in all, then left. The answers SHALL stay held throughout.

#### Scenario: Fails, then works (`failed_wake_is_retried_up_to_three_times`)
- **WHEN** the command exits 1 once and then 0, and in another run always exits 1
- **THEN** it runs twice in the first and three times in the second, and the answer is still Held

#### Scenario: Not installed (`missing_program_holds_the_wake_back`)
- **WHEN** no `codex` is found
- **THEN** nothing runs, the log names `no_program`, pages and answers work as usual, and the answer reads as stuck after 2 minutes

### Requirement: A Stuck Answer Shows
For a session the service wakes, an answer SHALL be stuck when the turn reads idle, no run is open and 2 minutes have passed since the latest of: when its oldest Held answer was made, its last wake, its last signal. The stuck time SHALL be the latest of those three. It SHALL come from stored data alone. When a session's answer gets stuck the service SHALL send one `ListeningChanged` for it within 30 s.

#### Scenario: The turn's end was lost (`lost_stop_reads_not_listening`)
- **WHEN** an open session has an answer held and a stored busy turn whose last signal was 31 minutes ago, and the service starts
- **THEN** no wake runs, and its page's owner has a `not_listening_since_ms`

#### Scenario: The wake timed out (`timed_out_wake_reads_not_listening`)
- **WHEN** a wake is killed at its time limit, no signal follows, and the service restarts
- **THEN** `not_listening_since_ms` is null until 2 minutes after the wake and set from then on, one `ListeningChanged` is sent, and no second wake runs

#### Scenario: The turn left the answer (`answer_left_by_a_woken_turn_reads_not_listening`)
- **WHEN** a woken session runs a turn and ends it with the answer still Held
- **THEN** `not_listening_since_ms` is set 2 minutes after the turn's last signal, and null again once the answer is Taken

#### Scenario: The last try failed (`answer_left_after_the_last_try_reads_not_listening`)
- **WHEN** the third try of a wake fails and the answer stays Held
- **THEN** `not_listening_since_ms` is set 2 minutes after that try, and one `ListeningChanged` is sent

#### Scenario: The hook that claimed it died (`answer_of_a_hook_that_died_reads_not_listening`)
- **WHEN** a hook claims the answer a wake covered and ends without an ack, and the claim's lease ends
- **THEN** no second wake runs for it, and `not_listening_since_ms` is set 2 minutes after the session's last signal

### Requirement: The Service Leaves Other Hosts Alone
The service SHALL run no wake command for a session of a host whose agents keep their own wait.

#### Scenario: Side by side (`only_hosts_the_service_wakes_are_woken`)
- **WHEN** answers are held for an idle Claude Code session and an idle open Codex session
- **THEN** one wake runs, for the Codex session, and the Claude Code session's `wait` exits as today
