## ADDED Requirements

### Requirement: Table Rebuild Migrations
A table-rebuild migration SHALL run only after every earlier pending migration has committed, with foreign keys off from before its transaction begins until after it ends, whether it succeeds or fails. Inside it, it SHALL read `user_version` again and apply nothing if another opener did, copy rows with an explicit column list, recreate the table's indexes, and abort if `PRAGMA foreign_key_check` reports a row. Migration `0006` SHALL rebuild `pages` so its type check accepts `blocks`.

#### Scenario: Every row survives (`migration_0006_keeps_every_row_and_accepts_blocks`)
- **WHEN** a version-5 database holding pages of every type with several versions, state, answers in every status, a pin, an unattended request, a run and a deleted page is opened
- **THEN** the schema version is 6, every row of every table reads back unchanged with `pages` columns in the same order and constraints, `pages_by_session` exists, `PRAGMA foreign_key_check` is empty, `PRAGMA foreign_keys` reads 1 on the returned connection, and a `pages` row of type `blocks` can be inserted

#### Scenario: A violation aborts the rebuild (`migration_rebuild_aborts_on_foreign_key_violation`)
- **WHEN** a version-5 database holding an answer whose page row is missing (inserted with foreign keys off) is opened
- **THEN** opening fails, and the database is still at version 5 with every row as it was

#### Scenario: Earlier migrations commit first (`earlier_migrations_commit_before_rebuild`)
- **WHEN** a version-4 database holding an answer whose page row is missing is opened
- **THEN** opening fails and the database is at version 5 with migration `0005` applied

#### Scenario: Racing openers (`racing_openers_apply_0006_once`)
- **WHEN** two threads open the same version-5 database at once
- **THEN** both succeed, the schema version is 6, `pages` holds each row once, one `.pre-v6` backup exists, and no temporary backup file is left

### Requirement: Backup Before Schema 6
Before applying migration `0006` to an existing database (version 1 to 5), `open` SHALL write a consistent copy, outside any migration transaction, with `VACUUM INTO` a uniquely named temporary file beside the database, then hard-link it to `agent-office.sqlite.pre-v6` and remove the temporary file. An existing `.pre-v6` file SHALL be kept, never overwritten. A new database and one already at version 6 SHALL get no backup.

#### Scenario: Backup written once (`backup_written_once_before_0006`)
- **WHEN** a version-5 database is opened, and then opened again
- **THEN** `agent-office.sqlite.pre-v6` exists after the first open, opens as a version-5 database holding the same pages, and is unchanged by the second open

#### Scenario: Existing backup kept (`existing_backup_is_kept_and_startup_continues`)
- **WHEN** a `.pre-v6` file is already beside a version-5 database that is opened
- **THEN** opening succeeds at version 6 and the file's bytes are unchanged

#### Scenario: No backup for a new database (`new_database_gets_no_backup`)
- **WHEN** a database is created on an empty home
- **THEN** no `.pre-v6` file exists

### Requirement: Going Back Before Block Pages
The README SHALL say how to go back to a schema-5 build: restore `.pre-v6` (losing everything since), or run its rollback script, which deletes block pages with every row that refers to them, rebuilds `pages` with the schema-5 type check and sets `user_version` to 5; then rename `.pre-v6` with a date suffix so a later upgrade writes a fresh backup. The script SHALL match `crates/ao-core/tests/fixtures/rollback_v6.sql` word for word.

#### Scenario: Rollback restores schema 5 (`readme_rollback_restores_v5_schema`)
- **WHEN** a version-6 database holding an options page and a blocks page with versions, state and answers has the README's rollback run on it
- **THEN** its schema version is 5, its `pages` table matches a fresh version-5 one, the options page and its rows are unchanged, nothing of the blocks page is left, and `PRAGMA foreign_key_check` is empty

## MODIFIED Requirements

### Requirement: Single Writer Store
The service SHALL own the only SQLite connection, in WAL mode with a busy timeout of 5000 ms, with all store calls on one dedicated thread. Opening SHALL create the schema at version 6, upgrade a version-1 to version-5 database in place, and be idempotent. Times SHALL be stored as integer milliseconds, UTC.

#### Scenario: Schema created (`open_creates_schema_v1`)
- **WHEN** the database is opened on an empty home
- **THEN** every table exists, including `deleted_pages` and `unattended_setting`, `sessions` has the `turn`, `last_hook_ms` and `path_env` columns, `runs` has `pid`, `pages` has `pinned_ms` and `updated_ms` and no `confirmed_version` or `confirmed_ms`, and the schema version is 6 (the test keeps its M1 name)

#### Scenario: Upgrade from version 1 (`migration_0002_adds_turn_columns`)
- **WHEN** a version-1 database holding a session row is opened
- **THEN** the schema version is 6 and that row reads `turn = 'idle'` with `last_hook_ms` NULL

#### Scenario: Upgrade from version 2 (`migration_0003_adds_deleted_pages`)
- **WHEN** a version-2 database holding a page is opened
- **THEN** the schema version is 6, `deleted_pages` exists and is empty, and the page reads back unchanged

#### Scenario: Upgrade from version 3 (`migration_0004_adds_unattended_setting`)
- **WHEN** a version-3 database holding a page with an unattended request and a closed run is opened
- **THEN** the schema version is 6, the setting reads off, the page and run read back unchanged apart from the dropped confirmation columns and the page's cleared unattended request, and the run's `pid` is NULL

#### Scenario: Upgrade from version 4 (`migration_0005_adds_list_fields`)
- **WHEN** a version-4 database holding a page at version 2, whose version 2 was published at 7000, is opened
- **THEN** the schema version is 6, the page reads `pinned_ms` NULL and `updated_ms` 7000, and it reads back otherwise unchanged

#### Scenario: WAL and busy timeout (`open_uses_wal_and_busy_timeout`)
- **WHEN** the database is opened
- **THEN** it is in WAL mode with a 5000 ms busy timeout

#### Scenario: Opening twice (`open_is_idempotent`)
- **WHEN** the database is opened a second time
- **THEN** nothing changes and no error occurs
