## MODIFIED Requirements

### Requirement: Hook Context Sources
The hook's session SHALL come from stdin `session_id`, else `CLAUDE_CODE_SESSION_ID`. Its folder SHALL be `CLAUDE_PROJECT_DIR` (the project root where the session started), else stdin `cwd`, else the current directory. Its records folder SHALL be Claude Code's config dir, found as the other commands find it. Every hook SHALL send its lifecycle signal to `POST /signals` (`hook user-prompt-submit` sends `prompt`, `hook post-tool-use` sends `step`) with the hook process's `PATH` as `path`.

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
`hook session-start` SHALL send the signal `start`, with `keep_turn: true` when stdin `source` is `compact`, and take nothing. When the session has no open run, someone attends it, and it owns pages or has answers held, it SHALL return `additionalContext` saying how many answers are held and that the agent should keep `agent-office wait` running in the background; otherwise, and always while a run is open or nobody attends, it SHALL print nothing.

#### Scenario: Resumed session with held answers (`session_start_records_and_takes_nothing`)
- **WHEN** a session with one answer held starts
- **THEN** its turn is idle, the context says one answer is held and names the background wait, and the answer is still Held

#### Scenario: Brand-new session (`session_start_prints_nothing_for_new_session`)
- **WHEN** a session that owns no page and has nothing held starts
- **THEN** stdout is empty and the session is registered

#### Scenario: Inside a run (`session_start_is_quiet_during_run`)
- **WHEN** a session that owns pages and has one answer held starts while it has an open run
- **THEN** stdout is empty
