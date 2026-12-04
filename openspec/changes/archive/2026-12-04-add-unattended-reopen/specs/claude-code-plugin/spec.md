# Spec Delta: Claude Code Plugin

## MODIFIED Requirements

### Requirement: Hook Context Sources
The hook's session SHALL come from stdin `session_id`, else `CLAUDE_CODE_SESSION_ID`. Its folder SHALL be `CLAUDE_PROJECT_DIR` (the project root where the session started), else stdin `cwd`, else the current directory. Its config dir SHALL be found as the other commands find it. Every hook event SHALL also send the hook process's `PATH` as `path`.

#### Scenario: Session from stdin wins (`hook_prefers_stdin_session_id`)
- **WHEN** stdin `session_id` and `CLAUDE_CODE_SESSION_ID` differ
- **THEN** the hook records and delivers for the stdin `session_id`

#### Scenario: Project folder wins (`hook_records_project_dir_as_folder`)
- **WHEN** `CLAUDE_PROJECT_DIR` is set and stdin `cwd` is a subfolder of it
- **THEN** the session's recorded folder is `CLAUDE_PROJECT_DIR`

#### Scenario: PATH sent (`hook_sends_its_path`)
- **WHEN** a hook runs with `PATH` set to a test value
- **THEN** the session's stored `PATH` is that value

### Requirement: SessionStart Registers Without Taking
`hook session-start` SHALL record `session_start` (with stdin `source`) and take nothing. When the session has no open run and owns pages or has answers held, it SHALL return `additionalContext` saying how many answers are held and that the agent should keep `agent-office wait` running in the background; otherwise, and always while a run is open, it SHALL print nothing.

#### Scenario: Resumed session with held answers (`session_start_records_and_takes_nothing`)
- **WHEN** a session with one answer held starts
- **THEN** its turn is idle, the context says one answer is held and names the background wait, and the answer is still Held

#### Scenario: Brand-new session (`session_start_prints_nothing_for_new_session`)
- **WHEN** a session that owns no page and has nothing held starts
- **THEN** stdout is empty and the session is registered

#### Scenario: Inside a run (`session_start_is_quiet_during_run`)
- **WHEN** a session that owns pages and has one answer held starts while it has an open run
- **THEN** stdout is empty

### Requirement: Stop Delivers or Ends the Turn
`hook stop` SHALL record only its final event. With stdin `stop_hook_active` true it SHALL record `stop_idle` and print nothing. Otherwise it SHALL read the session's status, claim held answers and, if any come back, block with them (`decision: "block"`) and record `stop_delivered`, ending with a line to start `agent-office wait` in the background again unless a run is open or the status can't be read. Otherwise, or on giving up, it SHALL record `stop_idle` and print nothing.

#### Scenario: Held answers keep the turn going (`stop_blocks_with_held_answers`)
- **WHEN** an answer is held and `hook stop` runs with `stop_hook_active: false`
- **THEN** it prints `decision: "block"` with the answer in `reason` and a last line saying to start the background wait again, the answer is Taken, and the turn is busy

#### Scenario: Inside a run (`stop_during_run_delivers_without_wait_line`)
- **WHEN** an eligible answer is held, the session has an open run, and `hook stop` runs with `stop_hook_active: false`
- **THEN** it blocks with the answer and no line about the background wait

#### Scenario: Status read failed (`stop_delivers_without_wait_line_when_status_fails`)
- **WHEN** an answer is held and the status read fails before `hook stop` claims
- **THEN** it still blocks with the answer, with no line about the background wait, and the answer is Taken

#### Scenario: Never blocks twice in a row (`stop_does_not_block_twice`)
- **WHEN** an answer is held and `hook stop` runs with `stop_hook_active: true`
- **THEN** it prints nothing, the answer is still Held, and the turn is idle

#### Scenario: Out of time (`stop_records_idle_when_it_gives_up`)
- **WHEN** the session is busy and `hook stop` gives up at 6 s before writing
- **THEN** it exits 0 with empty stdout within 10 s, and the turn is idle

### Requirement: Stop Nudges a Background Wait
When `hook stop` claimed nothing and the session owns pages with no `wait` connected and no open run, it SHALL read the status again after 500 ms; if still none is connected and no run is open, it SHALL block with a reason telling the agent to start `agent-office wait` in the background and then end its turn, and record `stop_delivered`.

#### Scenario: No wait connected (`stop_nudges_wait_when_none_connected`)
- **WHEN** a session owns a page, nothing is held, no `wait` is connected, and `hook stop` runs
- **THEN** it blocks with a reason naming `agent-office wait` and the background

#### Scenario: Inside a run (`stop_never_nudges_during_run`)
- **WHEN** a session owns a page, nothing is held, no `wait` is connected, it has an open run, and `hook stop` runs
- **THEN** it prints nothing and the turn is idle

#### Scenario: Wait already connected (`stop_is_quiet_when_wait_connected`)
- **WHEN** a session owns a page, nothing is held, a `wait` is connected, and `hook stop` runs
- **THEN** it prints nothing and the turn is idle

#### Scenario: Session without pages (`stop_is_quiet_for_session_without_pages`)
- **WHEN** a session owns no page, nothing is held, and `hook stop` runs
- **THEN** it prints nothing and the turn is idle

#### Scenario: Session never seen (`stop_is_quiet_for_unknown_session`)
- **WHEN** `hook stop` runs for a session the service has never seen
- **THEN** it exits 0 with empty stdout, and the session is then registered with its turn idle

## ADDED Requirements

### Requirement: Skill Covers Unattended Reopen
The skill SHALL say: pass `--request-unattended` only for a page where nothing leads to an outside write, and on every publish that should stay covered; in a run that agent-office reopened, do only what the answers ask, show the result on the page, leave outside writes for the owner, don't start `agent-office wait`, and end the turn.

#### Scenario: Skill states the unattended rules (`skill_covers_unattended_reopen`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `--request-unattended`, `every publish`, `outside write`, `reopened` and `end the turn`
