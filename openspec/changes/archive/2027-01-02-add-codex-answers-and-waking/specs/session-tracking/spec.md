## MODIFIED Requirements

### Requirement: Lifecycle Signals Are Checked
A `signal` that neither Lifecycle Signals Record Activity nor Interrupted Turns names, a bad session id, or a relative `folder` or `records_dir` SHALL be refused with `InvalidData` naming the field (422 `invalid_data` on the socket), writing nothing. A body with a field the route doesn't know, such as `event`, `source` or `config_dir`, SHALL be refused with 422 `invalid_data`.

#### Scenario: Unknown event (`unknown_hook_event_is_refused`)
- **WHEN** a signal named `pre_compact` or `session_start` is parsed
- **THEN** it is refused with `InvalidData{path:"signal"}`

#### Scenario: Bad session or folder in the store (`record_hook_refuses_bad_session_or_relative_folder`)
- **WHEN** a signal carries a session id starting with `-` or a relative folder
- **THEN** it is refused with `InvalidData` naming `session` or `folder`, and no row is written

#### Scenario: Bad fields on the socket (`post_session_hook_refuses_bad_fields`)
- **WHEN** `POST /signals` carries a bad `session`, a relative `folder` or `records_dir`, or an unknown `signal`
- **THEN** it gets 422 `invalid_data` naming that field

## ADDED Requirements

### Requirement: Interrupted Turns
`POST /signals` SHALL also take the signal `interrupt`, which sets the turn idle and marks the session's last turn as interrupted. Any other signal that sets the turn SHALL clear the mark; one with `keep_turn` SHALL leave both.

#### Scenario: Marked and cleared (`interrupt_ends_the_turn_until_the_next_signal`)
- **WHEN** a busy session sends `interrupt`, then a `step` with `keep_turn`, then a `prompt`
- **THEN** its turn is idle and marked, then the same, then busy with no mark, and `SessionChanged` is sent for the first and the last

### Requirement: Sessions Record the One Outside
Every signal SHALL set the session's `outer_session`: the session id of another host that the hook found in its environment. A signal without one SHALL clear it, and a hook SHALL leave the field out rather than send null. Nothing SHALL read it but the inner session route: not who gets an answer, a wake, a label, a reopen or the browser.

#### Scenario: Set and cleared (`outer_session_follows_every_signal`)
- **WHEN** a session's signals carry an outer id, then the same with `keep_turn`, then none
- **THEN** it is stored, still stored, then empty, and none of the three sends an event for it

### Requirement: Which of Two Sessions Is Inside
Of two sessions, the store SHALL name the one whose `outer_session` is the other, if the other's isn't it and both have sent a signal. Otherwise it SHALL say it can't tell: `contradiction` when each names the other, else `unknown`.

#### Scenario: Every record (`inner_session_covers_every_record`)
- **WHEN** it is asked about pairs where one names the other, each names the other, neither does, one was never heard, one has no row, and the middle and last of a chain of three
- **THEN** it names the inner one for the first and the chain, `contradiction` for the second and `unknown` for the rest, whichever order the ids are given in

### Requirement: The Session's Last Wake
The store SHALL keep the time of each session's last wake, set only together with a check that the session may be woken now, and able to be put back to its earlier value when the wake didn't go out. A signal SHALL leave it unchanged.

#### Scenario: Set once (`begin_wake_records_only_when_due`)
- **WHEN** two wakes are begun at once for a session with one held answer, and one for a session with none
- **THEN** exactly one succeeds, and the second session's time is unchanged

#### Scenario: Put back (`cancel_wake_restores_the_earlier_time`)
- **WHEN** a wake is begun and cancelled, and in another run a second one is begun before the first is cancelled
- **THEN** the first session's time is as before, and the second's is the later wake's
