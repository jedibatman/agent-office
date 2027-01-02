# unattended-reopen Specification

## Purpose

Lets a page reopen its closed session, unattended, to act on answers a person made there: only when the owner has turned the setting on, the page's agent asked for it, and every guard holds; within hard limits; and with Stop as the kill switch.

## Requirements

### Requirement: One Unattended Setting
The store SHALL keep one unattended setting, off by default, with the time it was last turned on (`on_ms`). Turning it on while off SHALL set `on_ms` to now; turning it on while on SHALL change nothing; turning it off SHALL keep `on_ms`. Each real change SHALL emit `SettingChanged {unattended}`.

#### Scenario: Off by default (`unattended_setting_is_off_by_default`)
- **WHEN** a new database is opened
- **THEN** the setting reads off with no `on_ms`

#### Scenario: Turn on, again, off (`set_unattended_records_on_time_once`)
- **WHEN** the setting is turned on at time 10, turned on again at 20, then turned off at 30
- **THEN** `on_ms` is 10 after each step, it reads off at the end, and exactly two `SettingChanged` events were sent

### Requirement: Turning On Needs the Native Dialog
The only way to turn the setting on SHALL be the browser route, which SHALL show a native macOS dialog through `/usr/bin/osascript` with a constant script and the message and title passed only as argv items after `--`. Only exit status 0 with stdout exactly `button returned:Turn On, gave up:false` (one trailing newline allowed) SHALL turn it on; Cancel, a timeout (`giving up after 60`), any other output, or an error SHALL leave it off. One dialog SHALL be open at a time.

#### Scenario: Script holds no caller text (`dialog_script_is_constant_and_text_is_argv`)
- **WHEN** the dialog arguments are built for a message and title that contain `" & do shell script "`
- **THEN** the three `-e` script lines equal the module constants, and the message and title appear only as the two argv items after `--`

#### Scenario: Only an exact Turn On confirms (`only_exact_turn_on_result_confirms`)
- **WHEN** the dialog output is parsed for `button returned:Turn On, gave up:false`, the same with a trailing newline, `button returned:, gave up:true`, `button returned:Turn On, gave up:true`, an empty string, and a non-zero exit
- **THEN** only the first two are `TurnOn`

#### Scenario: Dropped request keeps the dialog (`dropped_dialog_request_keeps_the_lock`)
- **WHEN** the request waiting on an open dialog is dropped and a second turn-on request arrives while that dialog is still showing
- **THEN** the second request is declined at once, and a new dialog can open only after the first one exits

### Requirement: A Page Is Eligible Only While Its Requested Version Is Current
A page SHALL be eligible for unattended reopen only while its current version was published with an unattended request.

#### Scenario: Requested version is current (`page_is_eligible_while_requested_version_is_current`)
- **WHEN** a page is published at version 1 with the request
- **THEN** it reads `unattended_requested: true`

#### Scenario: Republished without the request (`republish_without_request_makes_page_ineligible`)
- **WHEN** that page is published again as version 2 without the request
- **THEN** it reads `unattended_requested: false` and its answers never start a run

### Requirement: What Can Start a Run
A run SHALL be started only for Held answers that pass the eligibility predicate: the page is eligible, the answer was made by a person on a version then current and requested, after the setting's `on_ms` and the page's last Stop. One riding along ("Comments That Ride Along") SHALL start none. The setting SHALL be on, and the session SHALL have reported a hook. No run SHALL start while an update install holds new runs (see `self-update`); one held back SHALL be looked at again after.

#### Scenario: Agent-made answer (`agent_made_answer_never_starts_a_run`)
- **WHEN** an agent-made answer is held on an eligible page of a closed session with the setting on
- **THEN** no run starts

#### Scenario: Made before turn-on (`answer_made_before_turn_on_never_starts_a_run`)
- **WHEN** a person-made answer was made before the setting was turned on
- **THEN** no run starts for it

#### Scenario: Made before Stop (`answer_made_before_stop_never_starts_a_run`)
- **WHEN** a person-made answer on an eligible page was made before the session's last Stop
- **THEN** no run starts for it

#### Scenario: Made on a version that asked (`answers_made_on_a_requested_version_stay_eligible_after_republish`)
- **WHEN** 10 answers are made on a requested version, a run claims 8 and republishes with the request, and the person answers the new version mid-run
- **THEN** once the run closes, the next run takes the 2 left over and the new one (`run_republish_keeps_the_rest_eligible` checks the same through the runner)

#### Scenario: Plain republish withdraws them (`republish_without_request_withdraws_answers_made_on_a_requested_version`)
- **WHEN** a page holding an answer made on a requested version is published again without the request
- **THEN** no run starts for it, and one can once a later version asks again

#### Scenario: Made on a version that didn't ask (`answer_on_unrequested_version_stays_out_after_republish`)
- **WHEN** a person answers version 1 of a page that didn't request reopen, and the agent then publishes version 2 with the request
- **THEN** no run starts for that answer and an open run's hooks can't claim it; an answer on version 2 starts one

#### Scenario: Setting off (`setting_off_never_starts_a_run`)
- **WHEN** an eligible person-made answer is held for a closed session and the setting is off
- **THEN** no run starts, and one starts once the setting is turned on and a new eligible answer is made

#### Scenario: Unrequested page (`unrequested_page_never_starts_a_run`)
- **WHEN** a person-made answer is held on a page whose current version has no unattended request
- **THEN** no run starts

#### Scenario: Session without hooks (`session_without_hooks_is_never_reopened`)
- **WHEN** an eligible answer is held for a session that has only ever published
- **THEN** no run starts

#### Scenario: Held by an update (`no_run_opens_after_gate`, `cleared_hold_lets_runs_start_again`)
- **WHEN** an eligible answer arrives while new runs are held as an update install holds them, and the hold then clears
- **THEN** no run starts during the hold, and the run starts once the hold clears

### Requirement: Run Limits
At most 2 runs SHALL be open at once, at most 1 per session, and a session SHALL NOT start a run within 5 minutes of its previous run's start. These checks SHALL be made in the same transaction that opens the run.

#### Scenario: Two runs open (`third_run_waits_for_a_free_slot`)
- **WHEN** two runs are open and a third closed session has an eligible answer
- **THEN** the third starts only after one of the two ends

#### Scenario: Gap per session (`second_run_waits_for_the_gap`)
- **WHEN** a session's run ended and a new eligible answer arrives before 5 minutes have passed since that run started
- **THEN** the next run starts only once the 5 minutes have passed

### Requirement: The Run Command
The agent-host binding SHALL build, and the runner SHALL execute, `claude --resume <session> --print --permission-mode dontAsk --allowedTools Bash(agent-office:*)` as an argv list (no shell) in the session's hook-recorded folder, in its own process group, with `PATH` from the session's hooks (or the fallback list) and `CLAUDE_CONFIG_DIR` set only when the session's records folder is not `<user home>/.claude`. Its stdout and stderr SHALL be discarded.

#### Scenario: Command, folder and env (`run_uses_exact_argv_folder_and_env`)
- **WHEN** a run starts with a fake `claude` that records its argv, working folder and environment
- **THEN** the argv is exactly the command above, the folder is the session's, `PATH` is the session's recorded one, and `CLAUDE_CONFIG_DIR` is set for a non-default config dir

### Requirement: Run Input
A run SHALL claim up to 8 answers and write to stdin: the fixed note; the cut-off note when the session's previous run, not counting a `failed` one that never spawned, ended `failed`, `timed-out`, `stopped` or `service-restarted`; a blank line; then M3's delivery text. Left-out answers SHALL be released and the run SHALL list only those it gave. If none fit together, it SHALL give the first of its lead that fits alone; if none of its lead fits, it SHALL end `failed` without spawning.

#### Scenario: Note and answers (`run_input_has_note_then_answers`)
- **WHEN** a run starts for 2 eligible answers
- **THEN** stdin starts with the note, holds both answer ids, and the run's answer list is those 2

#### Scenario: At most eight claimed (`open_run_claims_at_most_eight`)
- **WHEN** the store opens a run for a session with 9 eligible answers held
- **THEN** it claims 8, lists all 8 on the run, and 1 stays Held

#### Scenario: Nine held (`run_takes_eight_and_leaves_the_rest_held`)
- **WHEN** 9 eligible answers are held
- **THEN** the run gives 8, and 1 is still Held

#### Scenario: After a cut-off run (`run_after_failure_carries_cut_off_note`)
- **WHEN** the session's previous run ended `failed`
- **THEN** the next run's stdin carries the cut-off note

#### Scenario: Two that fit only alone (`oversized_batch_narrows_to_an_answer_that_fits_alone`)
- **WHEN** two eligible answers are held whose lines each fit the text alone but not beside the line saying more are held
- **THEN** a run starts with exactly one of them, and the other stays Held

#### Scenario: Too long to show (`answer_too_long_to_show_never_spawns`)
- **WHEN** the only eligible answer is too long for the text
- **THEN** no `claude` process starts, three runs end `failed`, the answer is SetAside with reason `unattended runs failed 3 times`, and the next run carries no cut-off note

### Requirement: The Run Holds Its Answers
The runner SHALL renew its claims every 10 s for the life of the run, and the lease sweep SHALL skip Claimed answers listed on an open run, so the run's own hooks can't take the answers it was given, even after a sleep longer than the lease.

#### Scenario: Sleep past the lease (`lease_sweep_skips_answers_of_open_runs`)
- **WHEN** the lease sweep runs long after the leases of an open run's answers and of another session's plain claim ran out
- **THEN** only the plain claim returns to Held; the run's answers return to Held once the run is closed

#### Scenario: Own answers not redelivered (`reopen_run_does_not_redeliver_its_own_answers`)
- **WHEN** a run runs for 45 s and its fake `claude` calls `agent-office hook user-prompt-submit` and `agent-office hook stop` for the session every 10 s
- **THEN** no hook output contains the run's answer ids, and the answers are Taken once when the run exits 0

#### Scenario: Hooks can't take unrequested answers (`unattended_run_hooks_cannot_take_unrequested_page_answers`)
- **WHEN** during a run, a person answers a page of the same session whose current version has no unattended request, and the run's hook claims
- **THEN** the hook delivers nothing and the answer stays Held

### Requirement: Run Outcomes
Every run SHALL be recorded in `runs` with its outcome and exit code. On exit 0 the runner SHALL ack the run's answers: outcome `done`, or `ack-lost` when any ack fails with `LeaseLost`, which SHALL NOT be retried; an answer or page that no longer exists counts as done. Any other exit SHALL be `failed`, and its answers SHALL be released.

#### Scenario: Exit 0 (`run_exit_0_acks_answers`)
- **WHEN** the fake `claude` exits 0
- **THEN** the answers are Taken and the run's outcome is `done`

#### Scenario: Ack lost (`run_ack_lost_is_recorded_not_retried`)
- **WHEN** a run exits 0 and one of its acks comes back `LeaseLost` (the run's finish step given that ack result)
- **THEN** the outcome is `ack-lost`, the other answers are Taken, and the runner neither acks nor releases that answer again

#### Scenario: Delete during a run (`delete_during_run_is_refused_and_run_unaffected`)
- **WHEN** a person tries to delete the page of a run's answer while the run is going, and the run then exits 0
- **THEN** the delete is refused with `answers_pending` and the outcome is `done`

#### Scenario: Missing answer at finish (`finish_treats_not_found_as_done`)
- **WHEN** the finish step is given exit 0 and an ack result of `NotFound` for one answer
- **THEN** the outcome is `done`

#### Scenario: Failure releases (`run_failure_releases_answers`)
- **WHEN** the fake `claude` exits 1
- **THEN** the answers are Held again and the outcome is `failed`

### Requirement: Failure Cap
An answer that has been in 3 runs ending `failed` or `timed-out` SHALL be set aside with reason `unattended runs failed 3 times`. `stopped` and `service-restarted` runs SHALL NOT count.

#### Scenario: Three failures (`three_failed_runs_set_answers_aside`)
- **WHEN** the same answer is given to three runs that each exit 1
- **THEN** after the third it is SetAside with reason `unattended runs failed 3 times`

### Requirement: Time Cap
A run SHALL be ended after 15 minutes: SIGTERM to its process group, SIGKILL 5 s later, outcome `timed-out` whatever the exit status, answers released.

#### Scenario: Time cap (`run_over_cap_is_killed_and_timed_out`)
- **WHEN** the fake `claude` sleeps past the cap (shortened by a test hook)
- **THEN** its process group is ended and the outcome is `timed-out`

### Requirement: Stop
Stop SHALL be offered while the page's owner has an open run not yet stopped, and change nothing with none open. In one transaction it SHALL set the session's pages' `last_stop_ms` to now, mark the run stopped, and set aside (reason `stopped`) the run's claimed answers and each answer on those pages made by then that is Held, or Claimed since the run began; then SIGTERM the run's group, SIGKILL 5 s later. The run SHALL claim nothing more, end `stopped`, and not count toward the failure cap.

#### Scenario: Stop ends the run (`stop_ends_the_run`)
- **WHEN** a run's fake `claude` sleeps and Stop is pressed for one of the session's pages
- **THEN** its process group is gone within 6 s, the outcome is `stopped`, and its answers are SetAside with reason `stopped`

#### Scenario: Stop before the process starts (`stop_before_spawn_never_starts_the_process`)
- **WHEN** Stop is pressed after a run is opened but before its process is spawned (held there by a test hook)
- **THEN** no `claude` process is started, the run's outcome is `stopped`, its answers are SetAside with reason `stopped`, and every page the session owns has `last_stop_ms` set

#### Scenario: Held answers made before Stop (`stop_sets_aside_held_answers_made_before`)
- **WHEN** the session has a Held answer on another of its pages, made before Stop
- **THEN** it is SetAside with reason `stopped`, and every page the session owns has `last_stop_ms` set

#### Scenario: Answers the run's hooks took (`stop_sets_aside_answers_claimed_by_the_runs_hooks`)
- **WHEN** the run's own hook has claimed one answer without acking it, and taken and acked another, before Stop
- **THEN** the claimed one is SetAside with reason `stopped`, and the acked one stays Taken

#### Scenario: Answers left out before their release (`stop_sets_aside_answers_left_out_before_release`)
- **WHEN** Stop lands after the runner narrowed the run's list but before it released the answers it left out
- **THEN** those answers are SetAside with reason `stopped`, and the runner's late release changes nothing

#### Scenario: A claim from before the run (`stop_leaves_a_claim_made_before_the_run_alone`)
- **WHEN** another session's attended claim on a page predates the run, the run's session took the page over, and Stop lands
- **THEN** that answer stays Claimed

#### Scenario: Take-over carries no Stop (`takeover_does_not_mark_another_sessions_run_stopped`)
- **WHEN** a stopped session's page is taken over by a session whose run nobody stopped
- **THEN** that run doesn't read as stopped and its hooks still claim eligible answers

#### Scenario: A stopped run takes nothing more (`stopped_run_claims_nothing_more`)
- **WHEN** an eligible answer is made after Stop while the stopped run is still open, and the run's hook claims
- **THEN** the claim returns nothing, the answer stays Held, and it makes the session a candidate once the run closes

### Requirement: Runs Left Behind by a Restart
At start, before closing open runs, the service SHALL end each open run's process group whose pid is alive and whose command line holds `--resume` and the session id. On SIGTERM or SIGINT the service SHALL SIGTERM every running group, SIGKILL any still alive after the 5 s grace, then exit. Such runs close as `service-restarted` and do not count toward the failure cap.

#### Scenario: Orphan ended at start (`startup_ends_orphan_run_process`)
- **WHEN** the service is killed with SIGKILL while a fake `claude` run sleeps, and then started again
- **THEN** that process is gone and the run is closed with outcome `service-restarted`

#### Scenario: SIGTERM to the service (`service_sigterm_ends_run_processes`)
- **WHEN** the service gets SIGTERM while a fake `claude` run that ignores SIGTERM sleeps
- **THEN** the service exits 0, the run's group is gone right after the grace, and the run is left open for the next start

### Requirement: Closed Runs Are Pruned
The hourly prune SHALL remove closed runs older than 7 days and never an open run.

#### Scenario: Old runs pruned (`prune_removes_old_closed_runs_only`)
- **WHEN** prune runs with closed runs older and newer than 7 days and one open run
- **THEN** only the old closed runs are removed

### Requirement: Run Logs Hold Ids Only
Run log lines SHALL hold run ids, session ids, outcomes, exit codes and reason codes only, never the note, answer data, page titles, folders or `PATH`.

#### Scenario: No content in logs (`run_logs_hold_no_content`)
- **WHEN** a run starts and ends for an answer whose text and page title hold a marker string
- **THEN** the service log has the run and session ids and no marker, folder or `PATH`

### Requirement: A Run Starts Only When the Session Is Closed, Quiet and On Record
Before a run the runner SHALL ask the agent-host binding whether the session is live and when its record last changed, and SHALL start a run only when it isn't live and its record exists and is 20 s unchanged. When the binding can't find the session's records, the run SHALL be held back with reason `no_session_records` and rechecked after 30 s. For Claude Code the record is its newest transcript, `<records_dir>/projects/*/<session>.jsonl`, and the records are `<records_dir>/sessions/*.json`.

#### Scenario: Live process (`live_session_is_not_reopened`)
- **WHEN** a session file names the session with this test's own pid and its real start time
- **THEN** no run starts

#### Scenario: Own process found (`session_file_with_own_pid_is_live`)
- **WHEN** a session file names the session with this test's pid and the `procStart` that `ps` reports for it
- **THEN** the session is live

#### Scenario: Reused pid (`reused_pid_with_other_start_time_is_not_live`)
- **WHEN** a session file names the session with a live pid and a `procStart` 37 s away from the pid's start time
- **THEN** the session is not live

#### Scenario: Time zone shift (`start_time_off_by_whole_hours_counts_as_live`)
- **WHEN** a session file names the session with a live pid and a `procStart` exactly 1 h away from the pid's start time
- **THEN** the session counts as live

#### Scenario: Rounding (`start_time_a_second_off_counts_as_live`)
- **WHEN** a session file names the session with a live pid and a `procStart` 1 s or 2 s away from the pid's start time
- **THEN** the session counts as live

#### Scenario: Unknown file shape (`session_file_without_session_id_named_by_live_pid_counts_as_live`)
- **WHEN** a session file has no `sessionId` and is named by a live pid, or by the session id (`session_file_without_session_id_named_by_the_session_counts_as_live`)
- **THEN** the session counts as live; the same file under another name, or one naming another session, is passed over

#### Scenario: Unreadable sessions folder (`unreadable_sessions_folder_counts_as_live`)
- **WHEN** the `sessions` folder exists but can't be read
- **THEN** the session counts as live

#### Scenario: No sessions folder (`missing_sessions_folder_holds_the_run_back`)
- **WHEN** the records folder has no `sessions` folder
- **THEN** the liveness check reports no records, so the session doesn't count as closed

#### Scenario: No run without records (`run_waits_while_session_records_are_missing`)
- **WHEN** an eligible answer is held for a closed, quiet session whose records folder has no `sessions` folder, and the folder is then made
- **THEN** no run starts while it is missing, the runner logs `no_session_records`, and the run starts once the folder exists

#### Scenario: Unparseable start time (`unparseable_proc_start_counts_as_live`)
- **WHEN** a session file names the session with a live pid and a `procStart` in another format
- **THEN** the session counts as live

#### Scenario: Busy transcript (`recent_transcript_change_defers_the_run`)
- **WHEN** the transcript changed more recently than the quiet window (20 s; shortened by a test hook)
- **THEN** no run starts until the transcript has been quiet for the whole window

#### Scenario: Several transcripts (`transcript_age_reads_newest_match`)
- **WHEN** two project folders hold a transcript for the session, modified 60 s and 5 s ago
- **THEN** its transcript age is about 5 s

#### Scenario: No transcript (`missing_transcript_means_no_run`)
- **WHEN** no transcript file exists for the session
- **THEN** no run starts

### Requirement: Comments That Ride Along
A plain comment (one without `ask`), and a message whose thread is a plain comment, SHALL start no run while their page is Waiting on You, and MAY start one once it isn't (owner decision, 12/23/2026). An Ask, a reply-back in an Ask's thread, and any other message MAY start a run whatever the page waits on. Every one of them SHALL still pass the eligibility predicate, and a run or its hooks MAY claim any that do.

#### Scenario: Reading a question page (`plain_comment_rides_until_the_page_stops_waiting`)
- **WHEN** a person makes a plain comment on an eligible options page that is Waiting on You, and then submits it
- **THEN** no run is a candidate after the comment, and after the Submit one run claims both

#### Scenario: An Ask starts one (`ask_starts_a_run_while_the_page_waits`)
- **WHEN** a person makes an Ask on that waiting page, and in another session a person replies back in a plain comment's thread and then in an Ask's thread
- **THEN** the Ask makes its session a candidate, the reply-back in the plain thread doesn't, and the one in the Ask's thread does

#### Scenario: Pages that never wait (`plain_comment_starts_a_run_on_a_report_or_closed_page`)
- **WHEN** a plain comment is held on an eligible report, and another on an eligible plan page the agent then closes
- **THEN** each session is a candidate, the second from the moment its page closes

#### Scenario: A page being rewritten (`plain_comment_starts_a_run_while_the_page_is_rewritten`)
- **WHEN** a plain comment is held on an eligible options page nobody has answered, and the page's state gains `rewriting: true`
- **THEN** its session is a candidate from that moment, since no Submit can come to carry the comment

### Requirement: The Run's Note Covers Asks
The fixed note a run writes to stdin SHALL say to answer a comment with `ask` in its thread, with `agent-office reply`, and to change nothing because of it, and to do the same for a comment without `ask` that asks a question; and that only a Submit is a yes to anything consequential, while a message or comment never is and never closes a page that waits for its Submit. So both rules hold in a conversation that has an older copy of the skill.

#### Scenario: Note (`run_note_says_an_ask_changes_nothing`)
- **WHEN** a run starts for an Ask
- **THEN** the note on stdin contains `"ask": true`, `agent-office reply` and `change nothing`

#### Scenario: Only a Submit (`run_note_says_only_a_submit_is_a_yes`)
- **WHEN** a test reads the note
- **THEN** it says that only a Submit is a yes to anything consequential, that a message or comment never is and never closes a page that still waits, and that outside writes wait for the owner even after a Submit

#### Scenario: A question without `ask` (`run_note_covers_a_question_without_ask`)
- **WHEN** a test reads the note
- **THEN** it says to answer a comment that asks a question in its thread and change nothing because of it

### Requirement: A Run Says When More Are Held
When a run claimed 8 answers, so more may be waiting, or left some out for not fitting, the text on its stdin SHALL end with the line the hooks use, saying more answers are held. Where one answer is given alone and fits only without the line, the line SHALL be dropped.

#### Scenario: More are held (`run_says_when_more_answers_are_held`)
- **WHEN** 9 eligible answers are held, and one run takes 8 and the next the last
- **THEN** the first run's stdin ends with the line, and the second's has none

#### Scenario: Left out for not fitting (`run_given_one_answer_alone_says_the_others_are_held`)
- **WHEN** two answers are held, one too long to show, and the other fits the text beside the line
- **THEN** the run gives that one, followed by the line

#### Scenario: Fits only without the line (`run_drops_the_held_line_when_one_answer_fits_only_without_it`)
- **WHEN** two answers are held, one too long to show, and the other fits the text only without the line
- **THEN** the run gives that one, with no line

### Requirement: Submits and Asks Are Claimed First
Opening a run SHALL claim, within the limit of 8, first the answers that aren't plain comments or messages in a plain comment's thread, then those of these that may start a run, then the ones riding along, each group in delivery order, and SHALL open none without an answer that may start one. The first group present is the run's lead. If the run's text can hold none of its lead, the run SHALL give the others back before it ends `failed`, so no failure counts against them.

#### Scenario: Older comments don't crowd out a Submit (`open_run_claims_starters_before_riders`)
- **WHEN** a person makes 9 plain comments on a waiting page and then submits it
- **THEN** the run claims the Submit and the first 7 comments, the Submit first, and 2 comments stay Held

#### Scenario: A Submit too long to show (`riders_take_no_failure_for_a_starter_too_long_to_show`)
- **WHEN** a plain comment rides with a Submit too long for the text, through three runs
- **THEN** the Submit is SetAside with reason `unattended runs failed 3 times`, and the comment is Held with no failed run listing it

### Requirement: The Run's Note Covers a Rewrite
The fixed note SHALL say that a page of the session's own whose state still has `rewriting: true` is locked for the owner, that `agent-office answers` lists such pages, and to finish the rewrite and publish it, or, if it is sure no Submit has come on that version, or it had closed the page, set `rewriting` to `null`, with `closed: true` on such a page, and say why, before ending the turn; and that a Submit on such a page is input to the rewrite, not a yes.

#### Scenario: Note (`run_note_says_to_finish_a_rewrite`)
- **WHEN** a test reads the note
- **THEN** it contains `rewriting`, `publish` and `null`, says before ending the turn, and says that a Submit on such a page is not a yes

### Requirement: A Run Uses Its Session's Host
The runner SHALL ask the binding of the session's own host for the program, the liveness check, the record's age, the delivery text and the command. A session whose host isn't built in SHALL be held back with reason `no_host` and rechecked after 30 s, its answers still Held. At start, a leftover run SHALL be recognised by its session's host.

#### Scenario: Two hosts (`runner_asks_the_sessions_own_host`)
- **WHEN** an eligible answer is held for a session of each of two fake hosts, and only the second host says its session is closed
- **THEN** one run starts, for the second session, with the second host's program and delivery text

#### Scenario: Unknown host (`runner_holds_back_an_unknown_host`)
- **WHEN** an eligible answer is held for a session whose host isn't built in
- **THEN** no run starts, the log names `no_host`, and the answer is still Held

#### Scenario: Leftover run (`orphans_are_recognised_by_their_own_host`)
- **WHEN** two runs are left open, each with a live process, and only the first one's host says the process is its resume of the session
- **THEN** only the first process is ended, and both runs are closed

### Requirement: Hosts That Can't Be Reopened
A session whose host can't be reopened unattended SHALL be held back with reason `no_resume`, checked again after 30 s at the soonest, with its answers still Held. Codex is one until its own reopen change.

The owner's consent SHALL cover only the hosts it was asked for. Consent given before Codex can be reopened covers Claude Code alone, so a later build SHALL ask again before it reopens a Codex session.

#### Scenario: Codex session (`runner_holds_back_a_host_without_resume`)
- **WHEN** the setting was turned on before Codex was supported, and an eligible answer is held for a closed Codex session
- **THEN** no run starts, no `codex` process starts, and the log names `no_resume`
