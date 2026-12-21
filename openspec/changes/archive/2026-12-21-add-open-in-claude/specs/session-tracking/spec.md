## ADDED Requirements

### Requirement: Signals Record the Host Reference
`POST /signals` SHALL accept an optional `host_ref`, an opaque reference the agent host gives the session, of 1 to 128 of `A-Za-z0-9_-`. It SHALL be stored with the session; a signal without one SHALL leave the stored value unchanged; any other value SHALL be refused with `InvalidData` naming `host_ref`, writing nothing. A signal that changes the stored value SHALL send `SessionChanged`.

#### Scenario: Recorded and kept (`signal_records_and_keeps_host_ref`)
- **WHEN** a signal carries `host_ref: "local_1"`, a later one carries none, and a later one carries `local_2`
- **THEN** the stored reference is `local_1` after the first two and `local_2` after the third

#### Scenario: Refused (`signal_refuses_bad_host_ref`)
- **WHEN** signals carry an empty reference, one of 129 characters, and ones holding `/`, a space, a quote and a line break
- **THEN** each is refused with `InvalidData{path:"host_ref"}` and no row is written or changed

#### Scenario: Browsers hear of it (`host_ref_change_sends_session_changed`)
- **WHEN** an idle session's `stop_idle` signal carries its first reference, the next `stop_idle` carries the same one, and a `prompt` then carries a new one
- **THEN** the first sends one `SessionChanged` with `idle`, the second none, and the third exactly one, with `busy`

### Requirement: The Page's Host Reference
The store SHALL give the host reference of the session that owns a page, none when it has none, and `NotFound` for a page that doesn't exist.

#### Scenario: Owning session (`page_host_ref_reads_the_owning_session`)
- **WHEN** session A (reference `local_1`) publishes a page, session B (no reference) takes it over, and a missing page is asked for
- **THEN** the reference is `local_1`, then none, and the missing page is `NotFound`

## MODIFIED Requirements

### Requirement: Owner Status for the Browser
The store SHALL report, for a set of session ids, each session's label, its turn with the stale-turn rule applied at the time given, its `last_hook_ms`, `run_open`: whether it has a run with no end time, and `open_label`: the label the agent-host binding's rule gives for the session's stored host reference, or null when there is no reference, no rule, or the rule gives none.

#### Scenario: Stale rule and open run (`owner_status_applies_stale_rule_and_reports_open_run`)
- **WHEN** session A's last signal was a `step` 30 minutes and 1 ms ago and A has an open run, and session B's last signal was a `prompt` 1 minute ago and B has a run that has ended
- **THEN** A reads `turn: idle` and `run_open: true`, and B reads `turn: busy` and `run_open: false`, each with its label and `last_hook_ms`

#### Scenario: Open label from the rule (`owner_status_reports_open_label_from_rule`)
- **WHEN** a rule labels references starting `local_` as `Open`, session A has the reference `local_1`, session B has `other_1`, session C has none, and an unknown session is asked for too
- **THEN** A's `open_label` is `Open` and the other three are null
