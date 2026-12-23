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

### Requirement: Starters Are Claimed First
Opening a run SHALL claim answers that can start one first, then the others that pass the eligibility predicate, each in delivery order and within the same limit of 8, and SHALL open none without at least one starter. If the run's text can hold none of its starters, the run SHALL give the others back before it ends `failed`, so no failure counts against them.

#### Scenario: Older comments don't crowd out a Submit (`open_run_claims_starters_before_riders`)
- **WHEN** a person makes 9 plain comments on a waiting page and then submits it
- **THEN** the run claims the Submit and the first 7 comments, the Submit first, and 2 comments stay Held

#### Scenario: A Submit too long to show (`riders_take_no_failure_for_a_starter_too_long_to_show`)
- **WHEN** a plain comment rides with a Submit too long for the text, through three runs
- **THEN** the Submit is SetAside with reason `unattended runs failed 3 times`, and the comment is Held with no failed run listing it

## MODIFIED Requirements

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
