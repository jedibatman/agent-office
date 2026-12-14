## ADDED Requirements

### Requirement: Update Tables Migration
Migration 9 SHALL add the `update_setting` and `update_state` tables, each holding one row, as a plain migration, in the same transaction as any other pending plain migration, with no table rebuild and no backup file. Every existing row SHALL read back unchanged. The number is the migration's position in the list, so it is fixed when the change merges (AGENTS.md, Migration Numbers).

#### Scenario: Update tables added (`migration_0009_adds_update_tables`)
- **WHEN** a database at version 8, holding a page and a reply, is opened
- **THEN** the schema version is 9, every earlier row reads back unchanged, `update_setting` holds one row with mode `notify` and a NULL channel, `update_state` holds one row with `installing_json` NULL, `PRAGMA foreign_key_check` is empty, and no `.pre-v9` file exists

## MODIFIED Requirements

### Requirement: Single Writer Store
The service SHALL own the only SQLite connection, in WAL mode with a busy timeout of 5000 ms, with all store calls on one dedicated thread. Opening SHALL create the schema at version 9, upgrade a version-1 to version-8 database in place, and be idempotent. Times SHALL be stored as integer milliseconds, UTC.

#### Scenario: Schema created (`open_creates_schema_v1`)
- **WHEN** the database is opened on an empty home
- **THEN** every table exists, including `deleted_pages`, `unattended_setting`, `replies`, `update_setting` and `update_state`, `sessions` has the `records_dir`, `turn`, `last_hook_ms` and `path_env` columns, `runs` has `pid`, `pages` has `pinned_ms` and `updated_ms` and no `confirmed_version` or `confirmed_ms`, and the schema version is 9 (the test keeps its M1 name)

#### Scenario: Upgrade from version 1 (`migration_0002_adds_turn_columns`)
- **WHEN** a version-1 database holding a session row is opened
- **THEN** the schema version is 9 and that row reads `turn = 'idle'` with `last_hook_ms` NULL

#### Scenario: Upgrade from version 2 (`migration_0003_adds_deleted_pages`)
- **WHEN** a version-2 database holding a page is opened
- **THEN** the schema version is 9, `deleted_pages` exists and is empty, and the page reads back unchanged

#### Scenario: Upgrade from version 3 (`migration_0004_adds_unattended_setting`)
- **WHEN** a version-3 database holding a page with an unattended request and a closed run is opened
- **THEN** the schema version is 9, the setting reads off, the page and run read back unchanged apart from the dropped confirmation columns and the page's cleared unattended request, and the run's `pid` is NULL

#### Scenario: Upgrade from version 4 (`migration_0005_adds_list_fields`)
- **WHEN** a version-4 database holding a page at version 2, whose version 2 was published at 7000, is opened
- **THEN** the schema version is 9, the page reads `pinned_ms` NULL and `updated_ms` 7000, and it reads back otherwise unchanged

#### Scenario: WAL and busy timeout (`open_uses_wal_and_busy_timeout`)
- **WHEN** the database is opened
- **THEN** it is in WAL mode with a 5000 ms busy timeout

#### Scenario: Opening twice (`open_is_idempotent`)
- **WHEN** the database is opened a second time
- **THEN** nothing changes and no error occurs

### Requirement: Table Rebuild Migrations
A table-rebuild migration SHALL run only after every earlier pending migration has committed, with foreign keys off from before its transaction begins until after it ends, whether it succeeds or fails. Inside it, it SHALL read `user_version` again and apply nothing if another opener did, copy rows with an explicit column list, recreate the table's indexes, and abort if `PRAGMA foreign_key_check` reports a row. Migration `0006` SHALL rebuild `pages` so its type check accepts `blocks`.

#### Scenario: Every row survives (`migration_0006_keeps_every_row_and_accepts_blocks`)
- **WHEN** a version-5 database holding pages of every type with several versions, state, answers in every status, a pin, an unattended request, a run and a deleted page is opened
- **THEN** the schema version is 9, every row of every table reads back unchanged with `pages` columns in the same order and constraints, `pages_by_session` exists, `PRAGMA foreign_key_check` is empty, `PRAGMA foreign_keys` reads 1 on the returned connection, and a `pages` row of type `blocks` can be inserted

#### Scenario: A violation aborts the rebuild (`migration_rebuild_aborts_on_foreign_key_violation`)
- **WHEN** a version-5 database holding an answer whose page row is missing (inserted with foreign keys off) is opened
- **THEN** opening fails, and the database is still at version 5 with every row as it was

#### Scenario: Earlier migrations commit first (`earlier_migrations_commit_before_rebuild`)
- **WHEN** a version-4 database holding an answer whose page row is missing is opened
- **THEN** opening fails and the database is at version 5 with migration `0005` applied

#### Scenario: Racing openers (`racing_openers_apply_0006_once`)
- **WHEN** two threads open the same version-5 database at once
- **THEN** both succeed, the schema version is 9, `pages` holds each row once, one `.pre-v6` backup exists, and no temporary backup file is left

### Requirement: Backup Before Schema 6
Before applying migration `0006` to an existing database (version 1 to 5), `open` SHALL write a consistent copy, outside any migration transaction, with `VACUUM INTO` a uniquely named temporary file beside the database, then hard-link it to `agent-office.sqlite.pre-v6` and remove the temporary file. An existing `.pre-v6` file SHALL be kept, never overwritten. A new database and one already at version 6 SHALL get no backup.

#### Scenario: Backup written once (`backup_written_once_before_0006`)
- **WHEN** a version-5 database is opened, and then opened again
- **THEN** `agent-office.sqlite.pre-v6` exists after the first open, opens as a version-5 database holding the same pages, and is unchanged by the second open

#### Scenario: Existing backup kept (`existing_backup_is_kept_and_startup_continues`)
- **WHEN** a `.pre-v6` file is already beside a version-5 database that is opened
- **THEN** opening succeeds at version 9 and the file's bytes are unchanged

#### Scenario: No backup for a new database (`new_database_gets_no_backup`)
- **WHEN** a database is created on an empty home
- **THEN** no `.pre-v6` file exists

### Requirement: Replies Table Migration
Migration 8 SHALL add the `replies` table and its indexes as a plain migration, in the same transaction as any other pending plain migration, with no table rebuild and no backup file. Every existing row SHALL read back unchanged. The number is the migration's position in the list, so it is fixed when the change merges (design, Ordering and Overlap).

#### Scenario: Replies table added (`migration_adds_replies_table`)
- **WHEN** a database at the version before migration 8 (version 7), holding a page and a message, is opened
- **THEN** the schema version is 9, every earlier row reads back unchanged, `replies` exists with its columns, its unique client id per page, both indexes and its foreign keys to `pages` and `answers`, `PRAGMA foreign_key_check` is empty, and no `.pre-v8` file exists

### Requirement: Launchd Install
`agent-office service install` SHALL be safe to run twice. It SHALL copy the binary to a temp file in `<home>/bin/` and rename it into place as `<home>/bin/agent-office`, symlink `~/.local/bin/agent-office` to it (warning if `~/.local/bin` is not on `PATH`), write the LaunchAgent plist, then `launchctl bootout` (errors ignored) and `bootstrap gui/<uid>`. The plist SHALL carry in `EnvironmentVariables` the `PATH` install ran with, or `/usr/bin:/bin:/usr/sbin:/sbin` without one.

#### Scenario: Plist contents (`plist_has_label_runatload_keepalive_throttle_and_logs`)
- **WHEN** the plist is rendered for a home, a logs folder and a `PATH`
- **THEN** it has label `local.agent-office`, ProgramArguments `[<home>/bin/agent-office, service, run]`, EnvironmentVariables with `AGENT_OFFICE_HOME` and `PATH`, RunAtLoad, KeepAlive, ThrottleInterval 10, and StandardOutPath and StandardErrorPath in the logs folder

#### Scenario: PATH in the plist (`plist_carries_install_path`)
- **WHEN** `service install` runs with `PATH=/opt/tools/bin:/usr/bin`
- **THEN** the plist's `EnvironmentVariables` holds that `PATH`

#### Scenario: Install twice (manual check, task 7.4)
- **WHEN** `service install` runs a second time
- **THEN** it succeeds and leaves one running service

#### Scenario: Binary replaced by rename (code-review check; `install_replaces_the_binary_by_rename_never_in_place`)
- **WHEN** install runs while an earlier installed binary is running
- **THEN** the new binary is written to a temp file in `<home>/bin/` and renamed into place, never overwritten in place

### Requirement: Start-Up Order
On start the service SHALL: take the lock; remove any stale socket; write the token atomically; bind the socket (0600); bind TCP and write `service.json`; start the store thread, the lease sweeper (every 5 s) and the hourly prune. The store thread's first action SHALL be ending the processes of open runs left behind (see `unattended-reopen`) and then closing open runs (outcome `service-restarted`), before any request or the sweeper. The reopen runner and the notifier SHALL start after that.

#### Scenario: Open runs closed before serving (`startup_closes_open_runs`)
- **WHEN** the service starts with an open run left in the database
- **THEN** that run is closed with outcome `service-restarted` before the first request is served

#### Scenario: Stale socket from a crash (`stale_socket_is_replaced_on_start`)
- **WHEN** the service starts and a socket file is left from an earlier run
- **THEN** it removes the stale socket and binds a new one

#### Scenario: Installing cleared before serving (`installing_cleared_at_start`)
- **WHEN** the service starts with `installing` left set
- **THEN** the first request already reads `installing: null`

#### Scenario: Restart outcome recorded (`restart_records_outcome_once`)
- **WHEN** the service starts with `update-state.json` naming its own version
- **THEN** it records the install's outcome once and removes the file

### Requirement: Runner and Notifier Test Hooks
These overrides SHALL be test hooks (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only): `AGENT_OFFICE_RESUME_PROGRAM`, `AGENT_OFFICE_OSASCRIPT` and `AGENT_OFFICE_NOTIFIER` (program paths), and `AGENT_OFFICE_RUN_QUIET_MS`, `AGENT_OFFICE_RUN_SETTLE_MS`, `AGENT_OFFICE_RUN_GAP_MS`, `AGENT_OFFICE_RUN_CAP_MS`, `AGENT_OFFICE_RUN_GRACE_MS`, `AGENT_OFFICE_RUN_RENEW_MS` and `AGENT_OFFICE_RUN_SPAWN_DELAY_MS` (timings). So SHALL the update hooks listed in `self-update`.

#### Scenario: Run limits can't be loosened without test hooks (`run_overrides_need_test_hooks`)
- **WHEN** the runner's config is built from variables that set `AGENT_OFFICE_RUN_GAP_MS=1` and `AGENT_OFFICE_RESUME_PROGRAM`, with test hooks off
- **THEN** it has the 300,000 ms gap and no program override, while the same variables with test hooks on give a 1 ms gap and the override

#### Scenario: Update timings can't change without test hooks (`update_overrides_need_test_hooks`)
- **WHEN** the update config is built from variables that set `AGENT_OFFICE_UPDATE_CHECK_MS=1` and `AGENT_OFFICE_TEST_FEED_URL`, with test hooks off
- **THEN** it has the 6-hour interval and the GitHub feed over HTTPS, while the same variables with test hooks on give 1 ms and the test feed

### Requirement: Foreground Run
`agent-office service run` SHALL run the service in the foreground. It SHALL exit 0 when stopped by SIGTERM or SIGINT, 75 when it stops to restart into an installed update (see `self-update`), and 1 when it fails.

#### Scenario: Run in the foreground (`second_service_refuses_to_start`; every service test spawns `service run`)
- **WHEN** `service run` is started in a shell
- **THEN** the service runs until stopped, holding the lock

#### Scenario: Update restart exit code (`update_cli_delegates_to_running_service`)
- **WHEN** the service passes an install's gate and swaps in the new files
- **THEN** `service run` exits 75
