## ADDED Requirements

### Requirement: Sessions Record Their Host
Every session SHALL have a host: the id of the agent host that runs it, 1 to 32 of `a-z0-9-`, starting with a letter. A lifecycle signal SHALL set it, whatever was stored. A publish SHALL set it only while the session has never sent a signal. A malformed id SHALL be refused with `InvalidData` naming `host`, writing nothing. A signal that changes the stored host SHALL send `SessionChanged`.

#### Scenario: A signal sets the host (`signal_sets_the_sessions_host`)
- **WHEN** a session published under host `host-a`, and a signal then arrives for it from `host-b`
- **THEN** its host is `host-b`, one `SessionChanged` is sent for the change, and the next signal from `host-b` that changes nothing sends none

#### Scenario: A publish doesn't move it (`publish_keeps_a_signalled_host`)
- **WHEN** a session whose signal recorded `host-a` publishes under `host-b`
- **THEN** its host is still `host-a`, while a session that never sent a signal takes the host of its latest publish

#### Scenario: Refused (`malformed_host_is_refused`)
- **WHEN** a signal and a publish carry an empty host, one of 33 characters, and ones holding a capital, a space, `/` and a leading digit
- **THEN** each is refused with `InvalidData{path:"host"}` and no row is written or changed

### Requirement: Session Ids Are Shared by All Hosts
The session id SHALL stay the only key of a session, whatever its host. Pages, answers and runs SHALL keep naming a session by id alone.

#### Scenario: Two hosts side by side (`two_hosts_keep_their_own_pages_and_answers`)
- **WHEN** session A of `host-a` and session B of `host-b` in the same folder each own a page with an answer held, and each claims
- **THEN** each gets only its own page's answer

### Requirement: A Host the Build Doesn't Know
A session whose stored host isn't built into the running service SHALL keep its pages and answers. It SHALL have the default label, its folder's last component, and a null open label.

#### Scenario: Unknown host (`unknown_host_session_keeps_its_pages_and_default_label`)
- **WHEN** the database holds a session of the host `gone`, with the folder `/u/repos/alpha`, a host reference and a page with an answer held
- **THEN** its owner status reads `alpha` with a null `open_label`, and a claim returns the answer

## MODIFIED Requirements

### Requirement: Session Label
Every session SHALL have a display label made from its recorded folder, so the browser can name it without seeing the folder: the label the rule of the session's host gives for that folder, else the folder's last component. Claude Code's rule: when the folder's path has the components `.claude` and `worktrees` in a row followed by a name, the label is the component just before `.claude`.

#### Scenario: Labels from folders (`session_label_from_folder`)
- **WHEN** sessions are recorded with the folders `/u/repos/agent-office`, `/u/repos/agent-office/.claude/worktrees/objective-kare-432a8f`, `/u/repos/agent-office-add-unattended-reopen` and `/`, with Claude Code's rule
- **THEN** their labels are `agent-office`, `agent-office`, `agent-office-add-unattended-reopen` and the first 8 characters of the last session's id (the fallback below)

#### Scenario: Core default and a supplied rule (`session_label_uses_rule_then_last_component`)
- **WHEN** labels are made with no rule, and with a rule that labels one folder `x` and gives nothing for another
- **THEN** with no rule a worktree folder is labelled by its last component; with the rule the first folder is `x` and the second its last component

#### Scenario: Each host's own rule (`label_rule_is_the_sessions_host`)
- **WHEN** two sessions share a folder, one of `host-a`, whose rule labels it `x`, and one of `host-b`, whose rule gives nothing
- **THEN** the first is labelled `x` and the second by the folder's last component

### Requirement: Owner Status for the Browser
The store SHALL report, for a set of session ids, each session's label, its turn with the stale-turn rule applied at the time given, its `last_hook_ms`, `run_open`: whether it has a run with no end time, and `open_label`: the label that the rule of the session's host gives for its stored host reference, or null when there is no reference, no rule, or the rule gives none.

#### Scenario: Stale rule and open run (`owner_status_applies_stale_rule_and_reports_open_run`)
- **WHEN** session A's last signal was a `step` 30 minutes and 1 ms ago and A has an open run, and session B's last signal was a `prompt` 1 minute ago and B has a run that has ended
- **THEN** A reads `turn: idle` and `run_open: true`, and B reads `turn: busy` and `run_open: false`, each with its label and `last_hook_ms`

#### Scenario: Open label from the rule (`owner_status_reports_open_label_from_rule`)
- **WHEN** a rule labels references starting `local_` as `Open`, session A has the reference `local_1`, session B has `other_1`, session C has none, and an unknown session is asked for too
- **THEN** A's `open_label` is `Open` and the other three are null

#### Scenario: Not another host's rule (`open_label_uses_the_sessions_host`)
- **WHEN** sessions of `host-a` and `host-b` both have the reference `local_1`, and only `host-a`'s rule gives a label for it
- **THEN** only the first has an `open_label`

### Requirement: Signals Record the Host Reference
`POST /signals` SHALL accept an optional `host_ref`, the agent host's opaque reference for the session, of 1 to 128 of `A-Za-z0-9_-`, and store it. A signal without one SHALL leave the stored value unchanged, or clear it when the signal changes the session's host. Any other value SHALL be refused with `InvalidData` naming `host_ref`, writing nothing. A signal that changes the stored value SHALL send `SessionChanged`.

#### Scenario: Recorded and kept (`signal_records_and_keeps_host_ref`)
- **WHEN** a signal carries `host_ref: "local_1"`, a later one from the same host carries none, and a later one carries `local_2`
- **THEN** the stored reference is `local_1` after the first two and `local_2` after the third

#### Scenario: Another host (`host_change_clears_the_host_ref`)
- **WHEN** a session of `host-a` has the reference `local_1`, a signal from `host-b` carries none, a later one from `host-b` carries `b_1`, and one from `host-a` then carries `local_2`
- **THEN** the stored reference is none, then `b_1`, then `local_2`, and each of the three signals sends one `SessionChanged`

#### Scenario: Refused (`signal_refuses_bad_host_ref`)
- **WHEN** signals carry an empty reference, one of 129 characters, and ones holding `/`, a space, a quote and a line break
- **THEN** each is refused with `InvalidData{path:"host_ref"}` and no row is written or changed

#### Scenario: Browsers hear of it (`host_ref_change_sends_session_changed`)
- **WHEN** an idle session's `stop_idle` signal carries its first reference, the next `stop_idle` carries the same one, and a `prompt` then carries a new one
- **THEN** the first sends one `SessionChanged` with `idle`, the second none, and the third exactly one, with `busy`

### Requirement: The Page's Host Reference
The store SHALL give the host and the host reference of the session that owns a page: no reference when it has none, neither when the session has no row, and `NotFound` for a page that doesn't exist.

#### Scenario: Owning session (`page_host_ref_reads_the_owning_session`)
- **WHEN** session A (reference `local_1`) publishes a page, session B (no reference) takes it over, and a missing page is asked for
- **THEN** the reference is `local_1`, then none, each with its session's host, and the missing page is `NotFound`

### Requirement: Quiet Session Fields
Each quiet session candidate SHALL give the session's `id`, `label`, `turn` with the stale-turn rule applied, `last_hook_ms`, `held` count, `host` (null for an owner with no session row), `host_ref` (null when none), `pages` (the id and title of each page that made it qualify, oldest first) and `ref_moved_on`: whether another session of the same host with the same `host_ref` has a later `last_hook_ms`.

#### Scenario: Shared reference (`quiet_candidates_mark_a_reference_that_moved_on`)
- **WHEN** sessions A and B have the same `host_ref`, B heard from later, and A owns an open page
- **THEN** A is listed with `ref_moved_on: true`, and with `false` once A is the later one

#### Scenario: The same reference in two hosts (`reference_moves_on_only_within_its_host`)
- **WHEN** sessions of `host-a` and `host-b` have the same `host_ref`, the second heard from later, and the first owns an open page
- **THEN** the first is listed with `ref_moved_on: false`, and each listed session carries its `host`
