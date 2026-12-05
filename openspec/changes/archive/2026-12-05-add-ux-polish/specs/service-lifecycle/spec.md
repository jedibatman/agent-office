# Spec Delta: Service Lifecycle

## MODIFIED Requirements

### Requirement: Single Writer Store
The service SHALL own the only SQLite connection, in WAL mode with a busy timeout of 5000 ms, with all store calls on one dedicated thread. Opening SHALL create the schema at version 5, upgrade a version-1, version-2, version-3 or version-4 database in place, and be idempotent. Times SHALL be stored as integer milliseconds, UTC.

#### Scenario: Schema created (`open_creates_schema_v1`)
- **WHEN** the database is opened on an empty home
- **THEN** every table exists, including `deleted_pages` and `unattended_setting`, `sessions` has the `turn`, `last_hook_ms` and `path_env` columns, `runs` has `pid`, `pages` has `pinned_ms` and `updated_ms` and no `confirmed_version` or `confirmed_ms`, and the schema version is 5 (the test keeps its M1 name)

#### Scenario: Upgrade from version 1 (`migration_0002_adds_turn_columns`)
- **WHEN** a version-1 database holding a session row is opened
- **THEN** the schema version is 5 and that row reads `turn = 'idle'` with `last_hook_ms` NULL

#### Scenario: Upgrade from version 2 (`migration_0003_adds_deleted_pages`)
- **WHEN** a version-2 database holding a page is opened
- **THEN** the schema version is 5, `deleted_pages` exists and is empty, and the page reads back unchanged

#### Scenario: Upgrade from version 3 (`migration_0004_adds_unattended_setting`)
- **WHEN** a version-3 database holding a page with an unattended request and a closed run is opened
- **THEN** the schema version is 5, the setting reads off, the page and run read back unchanged apart from the dropped confirmation columns and the page's cleared unattended request, and the run's `pid` is NULL

#### Scenario: Upgrade from version 4 (`migration_0005_adds_list_fields`)
- **WHEN** a version-4 database holding a page at version 2, whose version 2 was published at 7000, is opened
- **THEN** the schema version is 5, the page reads `pinned_ms` NULL and `updated_ms` 7000, and it reads back otherwise unchanged

#### Scenario: WAL and busy timeout (`open_uses_wal_and_busy_timeout`)
- **WHEN** the database is opened
- **THEN** it is in WAL mode with a 5000 ms busy timeout

#### Scenario: Opening twice (`open_is_idempotent`)
- **WHEN** the database is opened a second time
- **THEN** nothing changes and no error occurs
