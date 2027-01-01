## ADDED Requirements

### Requirement: Wake Test Hooks
`AGENT_OFFICE_WAKE_FOLDER` (the one folder in which a wake's program is looked for), `AGENT_OFFICE_WAKE_SETTLE_MS`, `AGENT_OFFICE_WAKE_LIMIT_MS`, `AGENT_OFFICE_WAKE_OUT_MS` and `AGENT_OFFICE_WAKE_RECHECK_MS` SHALL be test hooks (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only). With test hooks on and no folder set, no wake SHALL run, so a test never reaches a real session.

#### Scenario: Off without test hooks (`wake_overrides_need_test_hooks`)
- **WHEN** the wake's config is built from variables that set all five, with test hooks off and then on
- **THEN** the first has 3 s, 20 s, 2 minutes, 30 s and the host's own folders, and the second has the values given

#### Scenario: Never a real program in tests (`test_hooks_without_wake_folder_run_nothing`, `no_wake_folder_runs_no_codex`)
- **WHEN** test hooks are on, no folder is set, and a `codex` is in `~/.local/bin`
- **THEN** it never runs

### Requirement: Answer Wake Mark Migration
Migration 15 SHALL add `woken_ms`, a nullable integer, to `answers`, NULL in every existing row, as a plain migration with no rebuild and no backup file. Every existing row SHALL stay as it was.

#### Scenario: Column added (`migration_0015_adds_the_wake_mark`)
- **WHEN** a version-14 database with answers in every status and a session that was already woken is opened, then opened again
- **THEN** the schema version is 15, every earlier row reads back unchanged, every answer's `woken_ms` is NULL, `PRAGMA foreign_key_check` is empty, no `.pre-v15` file exists, the session is due one wake and no second, and the second open changes nothing

## MODIFIED Requirements

### Requirement: Single Writer Store
The service SHALL own the only SQLite connection, in WAL mode with a busy timeout of 5000 ms, with all store calls on one dedicated thread. Opening SHALL create the schema at version 15, upgrade a version-1 to version-14 database in place, and be idempotent. Times SHALL be stored as integer milliseconds, UTC.

#### Scenario: Schema created (`open_creates_schema_v1`)
- **WHEN** the database is opened on an empty home
- **THEN** every table exists, including `deleted_pages`, `unattended_setting`, `replies`, `update_setting`, `update_state`, `assets`, `page_version_assets` and `settings`, `sessions` has the `records_dir`, `turn`, `last_hook_ms`, `path_env`, `host_ref`, `host`, `woken_ms`, `interrupted` and `outer_session` columns, `runs` has `pid`, `pages` has `pinned_ms` and `updated_ms` and no `confirmed_version` or `confirmed_ms`, `page_versions` has `type`, `answers` has `page_type` and `woken_ms`, and the schema version is 15 (the test keeps its M1 name)

#### Scenario: Upgrade from version 1 (`migration_0002_adds_turn_columns`)
- **WHEN** a version-1 database holding a session row is opened
- **THEN** the schema version is 15 and that row reads `turn = 'idle'` with `last_hook_ms` NULL

#### Scenario: Upgrade from version 2 (`migration_0003_adds_deleted_pages`)
- **WHEN** a version-2 database holding a page is opened
- **THEN** the schema version is 15, `deleted_pages` exists and is empty, and the page reads back unchanged

#### Scenario: Upgrade from version 3 (`migration_0004_adds_unattended_setting`)
- **WHEN** a version-3 database holding a page with an unattended request and a closed run is opened
- **THEN** the schema version is 15, the setting reads off, the page and run read back unchanged apart from the dropped confirmation columns and the page's cleared unattended request, and the run's `pid` is NULL

#### Scenario: Upgrade from version 4 (`migration_0005_adds_list_fields`)
- **WHEN** a version-4 database holding a page at version 2, whose version 2 was published at 7000, is opened
- **THEN** the schema version is 15, the page reads `pinned_ms` NULL and `updated_ms` 7000, and it reads back otherwise unchanged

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
- **THEN** the schema version is 15, every row of every table reads back unchanged with `pages` columns in the same order and constraints, `pages_by_session` exists, `PRAGMA foreign_key_check` is empty, `PRAGMA foreign_keys` reads 1 on the returned connection, and a `pages` row of type `blocks` can be inserted

#### Scenario: A violation aborts the rebuild (`migration_rebuild_aborts_on_foreign_key_violation`)
- **WHEN** a version-5 database holding an answer whose page row is missing (inserted with foreign keys off) is opened
- **THEN** opening fails, and the database is still at version 5 with every row as it was

#### Scenario: Earlier migrations commit first (`earlier_migrations_commit_before_rebuild`)
- **WHEN** a version-4 database holding an answer whose page row is missing is opened
- **THEN** opening fails and the database is at version 5 with migration `0005` applied

#### Scenario: Racing openers (`racing_openers_apply_0006_once`)
- **WHEN** two threads open the same version-5 database at once
- **THEN** both succeed, the schema version is 15, `pages` holds each row once, one `.pre-v6` backup exists, and no temporary backup file is left

### Requirement: Backup Before Schema 6
Before applying migration `0006` to an existing database (version 1 to 5), `open` SHALL write a consistent copy, outside any migration transaction, with `VACUUM INTO` a uniquely named temporary file beside the database, then hard-link it to `agent-office.sqlite.pre-v6` and remove the temporary file. An existing `.pre-v6` file SHALL be kept, never overwritten. A new database and one already at version 6 SHALL get no backup.

#### Scenario: Backup written once (`backup_written_once_before_0006`)
- **WHEN** a version-5 database is opened, and then opened again
- **THEN** `agent-office.sqlite.pre-v6` exists after the first open, opens as a version-5 database holding the same pages, and is unchanged by the second open

#### Scenario: Existing backup kept (`existing_backup_is_kept_and_startup_continues`)
- **WHEN** a `.pre-v6` file is already beside a version-5 database that is opened
- **THEN** opening succeeds at version 15 and the file's bytes are unchanged

#### Scenario: No backup for a new database (`new_database_gets_no_backup`)
- **WHEN** a database is created on an empty home
- **THEN** no `.pre-v6` file exists

### Requirement: Replies Table Migration
Migration 8 SHALL add the `replies` table and its indexes as a plain migration, in the same transaction as any other pending plain migration, with no table rebuild and no backup file. Every existing row SHALL read back unchanged. The number is the migration's position in the list, so it is fixed when the change merges (design, Ordering and Overlap).

#### Scenario: Replies table added (`migration_adds_replies_table`)
- **WHEN** a database at the version before migration 8 (version 7), holding a page and a message, is opened
- **THEN** the schema version is 15, every earlier row reads back unchanged, `replies` exists with its columns, its unique client id per page, both indexes and its foreign keys to `pages` and `answers`, `PRAGMA foreign_key_check` is empty, and no `.pre-v8` file exists

### Requirement: Update Tables Migration
Migration 9 SHALL add the `update_setting` and `update_state` tables, each holding one row, as a plain migration, in the same transaction as any other pending plain migration, with no table rebuild and no backup file. Every existing row SHALL read back unchanged. The number is the migration's position in the list, so it is fixed when the change merges (AGENTS.md, Migration Numbers).

#### Scenario: Update tables added (`migration_0009_adds_update_tables`)
- **WHEN** a database at version 8, holding a page and a reply, is opened
- **THEN** the schema version is 15, every earlier row reads back unchanged, `update_setting` holds one row with mode `notify` and a NULL channel, `update_state` holds one row with `installing_json` NULL, `PRAGMA foreign_key_check` is empty, and no `.pre-v9` file exists

### Requirement: Host Reference Migration
Migration 10 SHALL add the nullable text column `host_ref` to `sessions` as a plain migration, in the same transaction as any other pending plain migration, with no table rebuild and no backup file. Every existing row SHALL read back unchanged. The number is the migration's position in the list, so it is fixed when the change merges (AGENTS.md, Migration Numbers).

#### Scenario: Column added (`migration_10_adds_host_ref_and_keeps_rows`)
- **WHEN** a database at version 9, holding sessions, a page and an answer, is opened
- **THEN** the schema version is 15, every earlier row reads back unchanged, every session's `host_ref` is NULL, `PRAGMA foreign_key_check` is empty, and no `.pre-v10` file exists

### Requirement: Asset Tables Migration
Migration 11 SHALL add the `assets` table (one row per stored image) and the `page_version_assets` table (which kept version uses which image, with foreign keys to `page_versions` and `assets`) with an index by image, as a plain migration run with any other pending plain one, with no rebuild and no backup file. Every existing row SHALL read back unchanged. The number is the migration's place in the list, fixed when the change merges (AGENTS.md, Migration Numbers).

#### Scenario: Asset tables added (`migration_0011_adds_asset_tables`)
- **WHEN** a database at version 10, holding a page with two versions, a reply and the update rows, is opened
- **THEN** the schema version is 15, every earlier row reads back unchanged, `assets` and `page_version_assets` exist empty with their checks, keys and index, `PRAGMA foreign_key_check` is empty, and no `.pre-v11` file exists

### Requirement: Session Host Migration
Migration 12 SHALL add four columns to `sessions`: `host`, text, never NULL, `claude-code` for every existing row; `woken_ms`, a nullable integer; `interrupted`, an integer, never NULL, 0 for every existing row; and `outer_session`, nullable text. It SHALL be a plain migration, run with any other pending plain one, with no table rebuild and no backup file. Every existing row SHALL read back otherwise unchanged.

#### Scenario: Columns added (`migration_0012_adds_session_host_and_wake`)
- **WHEN** a database at version 11, holding two sessions, a page and an answer, is opened
- **THEN** the schema version is 15, every earlier row reads back unchanged, both sessions read `host` as `claude-code`, `woken_ms` and `outer_session` as NULL and `interrupted` as 0, `PRAGMA foreign_key_check` is empty, and no `.pre-v12` file exists

### Requirement: Settings Table Migration
Migration 14 SHALL add the `settings` table (`name`, `is_on`, `changed_ms`) with one row, `ask_on_pages`, off, as a plain migration with no rebuild and no backup file. Every existing row SHALL stay as it was.

#### Scenario: Settings table added (`migration_adds_settings_table`)
- **WHEN** a version-13 database with a page, a session and Unattended Reopen on is opened, then opened again
- **THEN** the schema version is 15, every earlier row reads back unchanged, `settings` holds that one row, `PRAGMA foreign_key_check` is empty, no `.pre-v14` file exists, and the second open changes nothing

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
