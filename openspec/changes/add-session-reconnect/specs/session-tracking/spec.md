## ADDED Requirements

### Requirement: Quiet Session Candidates
The store SHALL list the sessions that could need a reconnect: those with no open run that own a page that is not closed and not of type `work`, or a page of any kind with a Held answer. A `checks` page SHALL count as not closed only while one of its steps is `pending` or `running`.

#### Scenario: Which pages count (`quiet_candidates_need_an_open_page_or_a_held_answer`)
- **WHEN** sessions own, in turn, an open report, only a closed page, a closed page with a Held answer, only an open work page, and an open work page with a Held answer
- **THEN** the first, third and fifth are listed, each with the page that made it qualify, and the other two are not

#### Scenario: Finished checks (`quiet_candidates_leave_out_finished_checks`)
- **WHEN** sessions own, in turn, a checks page with a running step, one with a pending step, one whose steps are all `pass`, `fail` or `skipped`, one with no steps, and a finished one with a Held answer
- **THEN** the first, second and fifth are listed and the other two are not

#### Scenario: Open run (`quiet_candidates_leave_out_an_open_run`)
- **WHEN** a session with an open page has an open run
- **THEN** it is not listed, and it is once the run is closed

### Requirement: Quiet Session Fields
Each quiet session candidate SHALL give the session's `id`, `label`, `turn` with the stale-turn rule applied, `last_hook_ms`, `held` count, `host_ref` (null when none), `pages` (the id and title of each page that made it qualify, oldest first) and `ref_moved_on`: whether another session with the same `host_ref` has a later `last_hook_ms`.

#### Scenario: Shared reference (`quiet_candidates_mark_a_reference_that_moved_on`)
- **WHEN** sessions A and B have the same `host_ref`, B heard from later, and A owns an open page
- **THEN** A is listed with `ref_moved_on: true`, and with `false` once A is the later one

### Requirement: Quiet Session Order
Quiet session candidates SHALL run from the latest `last_hook_ms` to the oldest, sessions with none last. A page owner with no session row SHALL be listed with the fallback label, an idle turn and no reference.

#### Scenario: Order and unknown owners (`quiet_candidates_are_newest_first`)
- **WHEN** three sessions with open pages were heard from at different times and a fourth only published
- **THEN** they are listed newest first with the fourth last, its `last_hook_ms` null and its turn idle
