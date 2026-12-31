## ADDED Requirements

### Requirement: The Session's Last Nudge
The store SHALL keep the time of each session's last nudge, set only together with a check that the session may be nudged now, and able to be put back to its earlier value when the nudge didn't go out. A signal SHALL leave it unchanged.

#### Scenario: Set once (`begin_nudge_records_only_when_due`)
- **WHEN** two nudges are begun at once for a session with one held answer, and one for a session with none
- **THEN** exactly one succeeds, and the second session's time is unchanged

#### Scenario: Put back (`cancel_nudge_restores_the_earlier_time`)
- **WHEN** a nudge is begun and cancelled, and in another run a second one is begun before the first is cancelled
- **THEN** the first session's time is as before, and the second's is the later nudge's
