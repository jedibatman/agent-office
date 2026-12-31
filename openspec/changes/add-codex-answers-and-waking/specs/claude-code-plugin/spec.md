## ADDED Requirements

### Requirement: A Hook Without a Host Is Claude Code's
`agent-office hook <event>` SHALL be Claude Code's hook, whatever other host's variables are set, so the installed plugin needs no change. `agent-office hook --host claude-code <event>` SHALL do the same.

#### Scenario: Codex's variables present (`claude_hook_ignores_codex_variables`)
- **WHEN** `agent-office hook stop` runs with an answer held for its stdin session and `CODEX_SESSION_ID`, `CODEX_THREAD_ID` and `CODEX_HOME` set
- **THEN** its output is what it is without them, the session's host is `claude-code`, and its `outer_session` is the `CODEX_SESSION_ID`; without them, its signals have no such field
