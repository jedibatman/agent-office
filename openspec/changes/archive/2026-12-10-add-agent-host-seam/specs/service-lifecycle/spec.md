## MODIFIED Requirements

### Requirement: Runner and Notifier Test Hooks
These overrides SHALL be test hooks (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only): `AGENT_OFFICE_RESUME_PROGRAM`, `AGENT_OFFICE_OSASCRIPT` and `AGENT_OFFICE_NOTIFIER` (program paths), and `AGENT_OFFICE_RUN_QUIET_MS`, `AGENT_OFFICE_RUN_SETTLE_MS`, `AGENT_OFFICE_RUN_GAP_MS`, `AGENT_OFFICE_RUN_CAP_MS`, `AGENT_OFFICE_RUN_GRACE_MS`, `AGENT_OFFICE_RUN_RENEW_MS` and `AGENT_OFFICE_RUN_SPAWN_DELAY_MS` (timings).

#### Scenario: Run limits can't be loosened without test hooks (`run_overrides_need_test_hooks`)
- **WHEN** the runner's config is built from variables that set `AGENT_OFFICE_RUN_GAP_MS=1` and `AGENT_OFFICE_RESUME_PROGRAM`, with test hooks off
- **THEN** it has the 300,000 ms gap and no program override, while the same variables with test hooks on give a 1 ms gap and the override
