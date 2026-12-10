## RENAMED Requirements

- FROM: `### Requirement: Hook Events Record Activity`
- TO: `### Requirement: Lifecycle Signals Record Activity`

- FROM: `### Requirement: Hook Events Are Checked`
- TO: `### Requirement: Lifecycle Signals Are Checked`

- FROM: `### Requirement: Hooks Record the Session's PATH`
- TO: `### Requirement: Signals Record the Session's PATH`

## MODIFIED Requirements

### Requirement: Lifecycle Signals Record Activity
`POST /signals` with `{session, folder, records_dir, signal, keep_turn?}` SHALL insert or update the session's row (folder and records folder updated, `last_seen_ms` and `last_hook_ms` set to now) and set its turn: `prompt`, `step` and `stop_delivered` set it busy; `start` and `stop_idle` set it idle. With `keep_turn: true` the signal SHALL be recorded and the turn left as it was, whatever the signal.

#### Scenario: First hook registers the session (`hook_event_registers_new_session`)
- **WHEN** a `start` signal arrives for a session the store has never seen
- **THEN** the session's row exists with its folder and records folder, and its turn is idle

#### Scenario: Prompt starts a turn (`user_prompt_submit_sets_busy`)
- **WHEN** a `prompt` signal arrives
- **THEN** the session's turn is busy

#### Scenario: Empty stop ends a turn (`stop_idle_sets_idle`)
- **WHEN** a `stop_idle` signal arrives after a `step`
- **THEN** the session's turn is idle

#### Scenario: Compaction mid-turn (`session_start_from_compact_keeps_turn`)
- **WHEN** a `start` signal with `keep_turn: true` arrives while the turn is busy, or a `step` with `keep_turn: true` arrives while it is idle
- **THEN** the turn is unchanged, and the session's `last_hook_ms` is updated (Claude Code's binding sends this for a SessionStart from compaction)

### Requirement: Lifecycle Signals Are Checked
Any other `signal`, a bad session id, or a relative `folder` or `records_dir` SHALL be refused with `InvalidData` naming the field (422 `invalid_data` on the socket), writing nothing. A body with a field the route doesn't know, such as `event`, `source` or `config_dir`, SHALL be refused with 422 `invalid_data`.

#### Scenario: Unknown event (`unknown_hook_event_is_refused`)
- **WHEN** a signal named `pre_compact` or `session_start` is parsed
- **THEN** it is refused with `InvalidData{path:"signal"}`

#### Scenario: Bad session or folder in the store (`record_hook_refuses_bad_session_or_relative_folder`)
- **WHEN** a signal carries a session id starting with `-` or a relative folder
- **THEN** it is refused with `InvalidData` naming `session` or `folder`, and no row is written

#### Scenario: Bad fields on the socket (`post_session_hook_refuses_bad_fields`)
- **WHEN** `POST /signals` carries a bad `session`, a relative `folder` or `records_dir`, or an unknown `signal`
- **THEN** it gets 422 `invalid_data` naming that field

### Requirement: Signals Record the Session's PATH
`POST /signals` SHALL accept an optional `path`. One of at most 16 KiB SHALL be stored as the session's `PATH`; a longer or missing one SHALL leave the stored value unchanged.

#### Scenario: PATH recorded (`hook_records_path_up_to_16_kib`)
- **WHEN** a signal carries a `path`, and a later one carries a 17 KiB `path`, and a later one none
- **THEN** the stored `PATH` is the first one throughout

### Requirement: Stale Turns Count as Over
A turn SHALL read as idle once more than 30 minutes have passed since the session's last signal, whatever was last recorded.

#### Scenario: Busy turn with no hook for 30 minutes (`busy_turn_without_hook_for_30_min_reads_idle`)
- **WHEN** a session's last signal was a `step` 30 minutes and 1 ms ago
- **THEN** its status reports the turn as idle, while at exactly 30 minutes it still reads busy

### Requirement: Session Label
Every session SHALL have a display label made from its recorded folder, so the browser can name it without seeing the folder. The agent-host binding SHALL supply a label rule to the store; when the rule gives a label for the folder, that label SHALL be used; otherwise the label SHALL be the folder's last component. Claude Code's rule: when the folder's path has the components `.claude` and `worktrees` in a row followed by a name, the label is the component just before `.claude`.

#### Scenario: Labels from folders (`session_label_from_folder`)
- **WHEN** sessions are recorded with the folders `/u/repos/agent-office`, `/u/repos/agent-office/.claude/worktrees/objective-kare-432a8f`, `/u/repos/agent-office-add-unattended-reopen` and `/`, with Claude Code's rule
- **THEN** their labels are `agent-office`, `agent-office`, `agent-office-add-unattended-reopen` and the first 8 characters of the last session's id (the fallback below)

#### Scenario: Core default and a supplied rule (`session_label_uses_rule_then_last_component`)
- **WHEN** labels are made with no rule, and with a rule that labels one folder `x` and gives nothing for another
- **THEN** with no rule a worktree folder is labelled by its last component; with the rule the first folder is `x` and the second its last component

### Requirement: Owner Status for the Browser
The store SHALL report, for a set of session ids, each session's label, its turn with the stale-turn rule applied at the time given, its `last_hook_ms`, and `run_open`: whether it has a run with no end time.

#### Scenario: Stale rule and open run (`owner_status_applies_stale_rule_and_reports_open_run`)
- **WHEN** session A's last signal was a `step` 30 minutes and 1 ms ago and A has an open run, and session B's last signal was a `prompt` 1 minute ago and B has a run that has ended
- **THEN** A reads `turn: idle` and `run_open: true`, and B reads `turn: busy` and `run_open: false`, each with its label and `last_hook_ms`
