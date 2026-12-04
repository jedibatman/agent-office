# Spec Delta: Answers

## MODIFIED Requirements

### Requirement: Unattended Run Claim Filter
While the session has an open run (no end time), a claim SHALL return only Held answers that pass the eligibility predicate (the current version requested; made by a person on a version then current and requested; after `on_ms` and the last Stop), whether or not the setting is on now; others SHALL stay Held (owner decision 12/3/2026). Once a Stop has landed on the open run, a claim SHALL return nothing until the run closes. At startup, open runs SHALL be closed with outcome `service-restarted`.

#### Scenario: Open run filters the claim (`open_run_filters_claim_to_confirmed_person_made_answers`)
- **WHEN** a session has an open run and holds a person-made answer on an eligible page made after turn-on, an agent-made answer, a person-made answer on a page whose current version has no request, one made on an older version of the eligible page after it stopped being current, one made before turn-on, and one made before the last Stop
- **THEN** the claim returns only the first, and the rest stay Held (the test keeps its M1 name)

#### Scenario: Setting turned off during the run (`filter_ignores_setting_turned_off_mid_run`)
- **WHEN** the setting is turned off while a run is open and an eligible answer made before that is claimed
- **THEN** the claim returns it

#### Scenario: Stopped run (`stopped_run_claims_nothing_more`)
- **WHEN** a Stop has landed on the session's open run and an eligible answer is made after it
- **THEN** the claim returns nothing and the answer stays Held

#### Scenario: Closing open runs lifts the filter (`close_open_runs_lifts_the_filter`)
- **WHEN** the service closes open runs at startup with outcome `service-restarted`
- **THEN** the next claim for that session is no longer filtered
