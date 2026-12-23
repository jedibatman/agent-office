## ADDED Requirements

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

### Requirement: The Run's Note Covers Asks
The fixed note a run writes to stdin SHALL say to answer a comment with `ask` in its thread, with `agent-office reply`, and to change nothing because of it; and that only a Submit is a yes to anything consequential, while a message or comment never is and never closes a page that waits for its Submit. So both rules hold in a conversation that has an older copy of the skill.

#### Scenario: Note (`run_note_says_an_ask_changes_nothing`)
- **WHEN** a run starts for an Ask
- **THEN** the note on stdin contains `"ask": true`, `agent-office reply` and `change nothing`

#### Scenario: Only a Submit (`run_note_says_only_a_submit_is_a_yes`)
- **WHEN** a test reads the note
- **THEN** it says that only a Submit is a yes to anything consequential, that a message or comment never is and never closes a page that still waits, and that outside writes wait for the owner even after a Submit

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

## MODIFIED Requirements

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
