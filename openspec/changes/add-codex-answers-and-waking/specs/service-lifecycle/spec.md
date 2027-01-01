## ADDED Requirements

### Requirement: Wake Test Hooks
`AGENT_OFFICE_WAKE_FOLDER` (the one folder in which a wake's program is looked for), `AGENT_OFFICE_WAKE_SETTLE_MS`, `AGENT_OFFICE_WAKE_LIMIT_MS`, `AGENT_OFFICE_WAKE_OUT_MS` and `AGENT_OFFICE_WAKE_RECHECK_MS` SHALL be test hooks (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only). With test hooks on and no folder set, no wake SHALL run, so a test never reaches a real session.

#### Scenario: Off without test hooks (`wake_overrides_need_test_hooks`)
- **WHEN** the wake's config is built from variables that set all five, with test hooks off and then on
- **THEN** the first has 3 s, 20 s, 2 minutes, 30 s and the host's own folders, and the second has the values given

#### Scenario: Never a real program in tests (`test_hooks_without_wake_folder_run_nothing`, `no_wake_folder_runs_no_codex`)
- **WHEN** test hooks are on, no folder is set, and a `codex` is in `~/.local/bin`
- **THEN** it never runs

## MODIFIED Requirements

### Requirement: Answer Wake Mark Migration
Migration 15 SHALL add `woken_ms`, a nullable integer, to `answers`, NULL in every existing row, as a plain migration with no rebuild and no backup file. Every existing row SHALL stay as it was.

#### Scenario: Column added (`migration_0015_adds_the_wake_mark`)
- **WHEN** a version-14 database with answers in every status and a session that was already woken is opened, then opened again
- **THEN** the schema version is 15, every earlier row reads back unchanged, every answer's `woken_ms` is NULL, `PRAGMA foreign_key_check` is empty, no `.pre-v15` file exists, the session is due one wake and no second, and the second open changes nothing

### Requirement: Idle Footprint
One minute after start, with no activity, the service's resident memory SHALL be under 30 MB, and it SHALL do no polling beyond the 5 s lease sweep and the hourly prune. A sweep with no lease to expire SHALL take no write lock. The reopen runner SHALL set a recheck timer only while an eligible answer is held and held back by a guard, and the wake loop only while an answer is held for a session of a host the service wakes.

#### Scenario: Idle sweep takes no write lock (`sweep_with_nothing_to_expire_takes_no_write_lock`)
- **WHEN** the lease sweep runs while no Claimed answer's lease has ended
- **THEN** it returns without opening a write transaction

#### Scenario: Idle memory (acceptance check, task 8.3)
- **WHEN** `ps -o rss` is read one minute after the service starts
- **THEN** it shows under 30 MB

#### Scenario: No runner timer without candidates (`runner_sets_no_timer_without_candidates`)
- **WHEN** the setting is on and no eligible answer is held
- **THEN** the runner has no recheck timer set

#### Scenario: No wake timer without answers (`the_timer_runs_only_while_an_answer_is_held`)
- **WHEN** no session of a host the service wakes has an answer held, and later one does
- **THEN** the wake loop has no recheck timer at first, and one of at most 30 s after
