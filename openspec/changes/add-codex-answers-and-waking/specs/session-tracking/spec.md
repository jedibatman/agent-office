## ADDED Requirements

### Requirement: Interrupted Turns
`POST /signals` SHALL also take the signal `interrupt`, which sets the turn idle and marks the session's last turn as interrupted. Any other signal that sets the turn SHALL clear the mark; one with `keep_turn` SHALL leave both.

#### Scenario: Marked and cleared (`interrupt_ends_the_turn_until_the_next_signal`)
- **WHEN** a busy session sends `interrupt`, then a `step` with `keep_turn`, then a `prompt`
- **THEN** its turn is idle and marked, then the same, then busy with no mark, and `SessionChanged` is sent for the first and the last

### Requirement: The Session's Last Nudge
The store SHALL keep the time of each session's last nudge, set only together with a check that the session may be nudged now, and able to be put back to its earlier value when the nudge didn't go out. A signal SHALL leave it unchanged.

#### Scenario: Set once (`begin_nudge_records_only_when_due`)
- **WHEN** two nudges are begun at once for a session with one held answer, and one for a session with none
- **THEN** exactly one succeeds, and the second session's time is unchanged

#### Scenario: Put back (`cancel_nudge_restores_the_earlier_time`)
- **WHEN** a nudge is begun and cancelled, and in another run a second one is begun before the first is cancelled
- **THEN** the first session's time is as before, and the second's is the later nudge's
