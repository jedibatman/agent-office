## MODIFIED Requirements

### Requirement: What Can Start a Run
A run SHALL be started only for Held answers that pass the eligibility predicate: the page is eligible, the answer was made on a version that was current and requested at that moment, by a person, after the setting's `on_ms`, and after the page's last Stop. The setting SHALL be on, and the session SHALL have reported at least one hook. No run SHALL start while an update install holds new runs (see `self-update`); a candidate held back by it SHALL be looked at again once the hold clears.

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
