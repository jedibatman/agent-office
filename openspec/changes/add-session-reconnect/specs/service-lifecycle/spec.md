## MODIFIED Requirements

### Requirement: Test Overrides
The timing overrides `AGENT_OFFICE_SWEEP_MS` (the lease sweep), `AGENT_OFFICE_PING_TIMEOUT_MS` (`status`), `AGENT_OFFICE_RECONNECT_MS` (`wait`'s reconnect window) and `AGENT_OFFICE_RECHECK_MS` (the pause between `quiet-sessions`' two reads) SHALL be read in every build and are intended for tests; they change timings, not behaviour. `AGENT_OFFICE_LEASE_MS` is reserved and not yet read. Test hooks SHALL be switched on only by `AGENT_OFFICE_TEST_HOOKS=1` and only in debug builds.

#### Scenario: Release build ignores test hooks (`test_hooks_are_off_in_release_builds`)
- **WHEN** a release build starts with `AGENT_OFFICE_TEST_HOOKS=1`
- **THEN** no test hook is active
