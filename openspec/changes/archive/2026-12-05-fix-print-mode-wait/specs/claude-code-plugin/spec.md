## MODIFIED Requirements

### Requirement: SessionStart Registers Without Taking
`hook session-start` SHALL record `session_start` (with stdin `source`) and take nothing. When the session has no open run, someone attends it, and it owns pages or has answers held, it SHALL return `additionalContext` saying how many answers are held and that the agent should keep `agent-office wait` running in the background; otherwise, and always while a run is open or nobody attends, it SHALL print nothing.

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
`hook stop` SHALL record only its final event. With stdin `stop_hook_active` true it SHALL record `stop_idle` and print nothing. Otherwise it SHALL read the session's status, claim held answers and, if any come back, block with them (`decision: "block"`) and record `stop_delivered`, ending with a line to start `agent-office wait` in the background again unless a run is open, nobody attends, or the status can't be read. Otherwise, or on giving up, it SHALL record `stop_idle` and print nothing.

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
When `hook stop` claimed nothing and someone attends the session and it owns pages with no `wait` connected and no open run, it SHALL read the status again after 500 ms; if still none is connected and no run is open, it SHALL block with a reason telling the agent to start `agent-office wait` in the background and then end its turn, and record `stop_delivered`.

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

### Requirement: Skill States the Answer Rules
The skill SHALL state: act on an answer only when its version matches the page's current version, and once per answer id; for anything consequential, act only on person-made answers (`by_person: true`); never put secrets or local paths on a page; patch only your own Work row; keep `agent-office wait` running in the background while you own pages (except in a reopened run or a session nobody attends), and when it exits run `agent-office take`, act, and start the wait again before ending the turn.

#### Scenario: Skill states each rule (`skill_states_required_rules`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `current version`, `once per answer id`, `by_person`, `secrets`, `local paths`, `your own Work row`, `agent-office wait`, `run_in_background` and `agent-office take`

## ADDED Requirements

### Requirement: Hooks Know When Nobody Attends
A session SHALL count as one nobody attends when the hook's `CLAUDE_CODE_SESSION_ATTENDED` is exactly `0`, as Claude Code sets it in `claude -p`; unset or any other value counts as attended. In such a session the hooks SHALL give no advice to keep a background wait, as inside an open run.

#### Scenario: SessionStart (`session_start_is_quiet_in_print_mode`)
- **WHEN** a session that owns pages and has one answer held starts with `CLAUDE_CODE_SESSION_ATTENDED` set to `0`
- **THEN** stdout is empty and the answer is still Held; with the variable `1` or empty it names the background wait

#### Scenario: Stop delivery (`stop_in_print_mode_delivers_without_wait_line`)
- **WHEN** an answer is held and `hook stop` runs with `CLAUDE_CODE_SESSION_ATTENDED` set to `0`
- **THEN** it blocks with the answer and no line about the background wait, and the answer is Taken

#### Scenario: No nudge (`stop_never_nudges_in_print_mode`)
- **WHEN** a session owns a page, nothing is held, no `wait` is connected, no run is open, and `hook stop` runs with `CLAUDE_CODE_SESSION_ATTENDED` set to `0`
- **THEN** it prints nothing and the turn is idle; with the variable `1` it nudges

### Requirement: Skill Covers Unattended Sessions
The skill SHALL say that in a session nobody attends, such as `claude -p` (`CLAUDE_CODE_SESSION_ATTENDED` is `0`), a background task keeps the process from exiting, so the agent doesn't start a background wait there, with or without `--timeout` (a plain one is refused), takes any held answers, acts, and ends its turn.

#### Scenario: Skill states the exception (`skill_says_no_background_wait_in_print_mode`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `claude -p`, `CLAUDE_CODE_SESSION_ATTENDED`, `keeps the process from exiting` and "with or without `--timeout`"
