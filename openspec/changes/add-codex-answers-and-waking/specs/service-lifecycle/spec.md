## ADDED Requirements

### Requirement: Nudge Test Hooks
`AGENT_OFFICE_NUDGE_PROGRAM` (a program path), `AGENT_OFFICE_NUDGE_SETTLE_MS`, `AGENT_OFFICE_NUDGE_LIMIT_MS`, `AGENT_OFFICE_NUDGE_OUT_MS` and `AGENT_OFFICE_NUDGE_RECHECK_MS` SHALL be test hooks (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only). With test hooks on and no program set, no nudge SHALL run, so a test never reaches a real session.

#### Scenario: Off without test hooks (`nudge_overrides_need_test_hooks`)
- **WHEN** the nudge's config is built from variables that set all five, with test hooks off and then on
- **THEN** the first has 3 s, 10 s, 2 minutes, 30 s and no program override, and the second has the values given

#### Scenario: Never a real program in tests (`test_hooks_without_nudge_program_run_nothing`)
- **WHEN** test hooks are on, no program is set, and a `codex` is on the session's `PATH`
- **THEN** it never runs
