# Spec Delta: Service Lifecycle

## MODIFIED Requirements

### Requirement: Single Writer Store
The service SHALL own the only SQLite connection, in WAL mode with a busy timeout of 5000 ms, with all store calls on one dedicated thread. Opening SHALL create the schema at version 4, upgrade a version-1, version-2 or version-3 database in place, and be idempotent. Times SHALL be stored as integer milliseconds, UTC.

#### Scenario: Schema created (`open_creates_schema_v1`)
- **WHEN** the database is opened on an empty home
- **THEN** every table exists, including `deleted_pages` and `unattended_setting`, `sessions` has the `turn`, `last_hook_ms` and `path_env` columns, `runs` has `pid`, `pages` has no `confirmed_version` or `confirmed_ms`, and the schema version is 4 (the test keeps its M1 name)

#### Scenario: Upgrade from version 1 (`migration_0002_adds_turn_columns`)
- **WHEN** a version-1 database holding a session row is opened
- **THEN** the schema version is 4 and that row reads `turn = 'idle'` with `last_hook_ms` NULL

#### Scenario: Upgrade from version 2 (`migration_0003_adds_deleted_pages`)
- **WHEN** a version-2 database holding a page is opened
- **THEN** the schema version is 4, `deleted_pages` exists and is empty, and the page reads back unchanged

#### Scenario: Upgrade from version 3 (`migration_0004_adds_unattended_setting`)
- **WHEN** a version-3 database holding a page with an unattended request and a closed run is opened
- **THEN** the schema version is 4, the setting reads off, the page and run read back unchanged apart from the dropped confirmation columns and the page's cleared unattended request, and the run's `pid` is NULL

#### Scenario: WAL and busy timeout (`open_uses_wal_and_busy_timeout`)
- **WHEN** the database is opened
- **THEN** it is in WAL mode with a 5000 ms busy timeout

#### Scenario: Opening twice (`open_is_idempotent`)
- **WHEN** the database is opened a second time
- **THEN** nothing changes and no error occurs

### Requirement: Start-Up Order
On start the service SHALL: take the lock; remove any stale socket; write the token atomically; bind the socket (0600); bind TCP and write `service.json`; start the store thread, the lease sweeper (every 5 s) and the hourly prune. The store thread's first action SHALL be ending the processes of open runs left behind (see `unattended-reopen`) and then closing open runs (outcome `service-restarted`), before any request or the sweeper. The reopen runner and the notifier SHALL start after that.

#### Scenario: Open runs closed before serving (`startup_closes_open_runs`)
- **WHEN** the service starts with an open run left in the database
- **THEN** that run is closed with outcome `service-restarted` before the first request is served

#### Scenario: Stale socket from a crash (`stale_socket_is_replaced_on_start`)
- **WHEN** the service starts and a socket file is left from an earlier run
- **THEN** it removes the stale socket and binds a new one

### Requirement: Idle Footprint
One minute after start, with no activity, the service's resident memory SHALL be under 30 MB, and it SHALL do no polling beyond the 5 s lease sweep and the hourly prune. A sweep with no lease to expire SHALL take no write lock. The reopen runner SHALL set a recheck timer only while an eligible answer is held and held back by a guard.

#### Scenario: Idle sweep takes no write lock (`sweep_with_nothing_to_expire_takes_no_write_lock`)
- **WHEN** the lease sweep runs while no Claimed answer's lease has ended
- **THEN** it returns without opening a write transaction

#### Scenario: Idle memory (acceptance check, task 8.3)
- **WHEN** `ps -o rss` is read one minute after the service starts
- **THEN** it shows under 30 MB

#### Scenario: No runner timer without candidates (`runner_sets_no_timer_without_candidates`)
- **WHEN** the setting is on and no eligible answer is held
- **THEN** the runner has no recheck timer set

## ADDED Requirements

### Requirement: Runner and Notifier Test Hooks
These overrides SHALL be test hooks (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only): `AGENT_OFFICE_CLAUDE`, `AGENT_OFFICE_OSASCRIPT` and `AGENT_OFFICE_NOTIFIER` (program paths), and `AGENT_OFFICE_RUN_QUIET_MS`, `AGENT_OFFICE_RUN_SETTLE_MS`, `AGENT_OFFICE_RUN_GAP_MS`, `AGENT_OFFICE_RUN_CAP_MS`, `AGENT_OFFICE_RUN_GRACE_MS`, `AGENT_OFFICE_RUN_RENEW_MS` and `AGENT_OFFICE_RUN_SPAWN_DELAY_MS` (timings).

#### Scenario: Run limits can't be loosened without test hooks (`run_overrides_need_test_hooks`)
- **WHEN** the runner's config is built from variables that set `AGENT_OFFICE_RUN_GAP_MS=1` and `AGENT_OFFICE_CLAUDE`, with test hooks off
- **THEN** it has the 300,000 ms gap and no `claude` override, while the same variables with test hooks on give a 1 ms gap and the override

### Requirement: Notifier Bundle Install
`service install` SHALL copy `AgentOfficeNotifier.app` from `<exe dir>/../notifier/`, when present, to a temp name in `<home>` and rename it into place as `<home>/AgentOfficeNotifier.app`; with none present, or when the copy fails, it SHALL warn once and go on. `service uninstall` SHALL remove `<home>/AgentOfficeNotifier.app` and any leftover `.AgentOfficeNotifier.app.<pid>.tmp` and `.old` copies, and nothing else of the home.

#### Scenario: Notifier placed (`install_places_notifier_bundle_by_rename`)
- **WHEN** install's file step runs against test targets with a notifier bundle beside the binary, and again with none
- **THEN** the first leaves `<home>/AgentOfficeNotifier.app` with the bundle's files, and the second warns once and leaves the earlier bundle alone

#### Scenario: Copy fails (`install_goes_on_when_notifier_copy_fails`)
- **WHEN** install's file step runs with a notifier bundle beside the binary that can't be read
- **THEN** it warns once, installs the binary and bootstraps the service, and leaves the earlier bundle and no temp copy

#### Scenario: Notifier removed (`uninstall_removes_notifier_bundle_only`)
- **WHEN** uninstall's file step runs against test targets holding the notifier bundle and the database
- **THEN** the bundle is gone and the database is still there
