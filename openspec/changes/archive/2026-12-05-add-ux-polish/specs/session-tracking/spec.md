# Spec Delta: Session Tracking

## ADDED Requirements

### Requirement: Session Label
Every session SHALL have a display label made from its recorded folder, so the browser can name it without seeing the folder: when the folder's path has the components `.claude` and `worktrees` in a row followed by a name, the label SHALL be the component just before `.claude`; otherwise it SHALL be the folder's last component.

#### Scenario: Labels from folders (`session_label_from_folder`)
- **WHEN** sessions are recorded with the folders `/u/repos/agent-office`, `/u/repos/agent-office/.claude/worktrees/objective-kare-432a8f`, `/u/repos/agent-office-add-unattended-reopen` and `/`
- **THEN** their labels are `agent-office`, `agent-office`, `agent-office-add-unattended-reopen` and the first 8 characters of the last session's id (the fallback below)

### Requirement: Label Fallback and Length
A folder with no usable component, or a session with no row, SHALL be labelled with the first 8 characters of its id. A label SHALL be at most 64 characters, cut at a character boundary.

#### Scenario: Fallback and cut (`session_label_falls_back_and_is_cut`)
- **WHEN** labels are made for an unknown session id and for a folder whose last component is 100 characters
- **THEN** the first is the id's first 8 characters and the second is that component's first 64 characters

### Requirement: Owner Status for the Browser
The store SHALL report, for a set of session ids, each session's label, its turn with the stale-turn rule applied at the time given, its `last_hook_ms`, and `run_open`: whether it has a run with no end time.

#### Scenario: Stale rule and open run (`owner_status_applies_stale_rule_and_reports_open_run`)
- **WHEN** session A's last hook was a `post_tool_use` 30 minutes and 1 ms ago and A has an open run, and session B's last hook was a `user_prompt_submit` 1 minute ago and B has a run that has ended
- **THEN** A reads `turn: idle` and `run_open: true`, and B reads `turn: busy` and `run_open: false`, each with its label and `last_hook_ms`
