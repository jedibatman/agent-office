# service-lifecycle Specification

## Purpose

How the agent-office service starts, where it keeps its files, how only one instance runs per home, how it is installed under launchd, and how status tells a slow service from a dead one.

## Requirements

### Requirement: Paths and Overrides
The home SHALL be `~/Library/Application Support/agent-office/` (mode 0700), overridden by `AGENT_OFFICE_HOME`, which SHALL be absolute (a relative value is refused with an error naming it); logs `~/Library/Logs/agent-office/`; the installed binary `<home>/bin/agent-office`; the launchd label `local.agent-office`.

#### Scenario: Home override (`socket_and_home_permissions_are_owner_only`)
- **WHEN** `AGENT_OFFICE_HOME` is set
- **THEN** the service keeps its database, lock, socket, token and `service.json` under that folder, created with mode 0700

#### Scenario: Relative home (`relative_home_is_refused`, `relative_home_exits_2`)
- **WHEN** `AGENT_OFFICE_HOME` is a relative path
- **THEN** `service run` exits 1 and the agent commands exit 2, each naming `AGENT_OFFICE_HOME`, and nothing is created

### Requirement: Loopback Port
The service SHALL listen on `127.0.0.1` only, on port 4790 by default, overridden by `AGENT_OFFICE_PORT`, where `0` means any free port. It SHALL never use ports 4700–4741. It SHALL write the port it actually bound, and its pid, to `<home>/service.json` (mode 0600).

#### Scenario: Port zero (`port_zero_writes_actual_port`)
- **WHEN** the service starts with `AGENT_OFFICE_PORT=0`
- **THEN** `service.json` holds the port it actually bound, and `/healthz` answers on it

#### Scenario: Port in use (`port_clash_names_the_address`)
- **WHEN** the service starts on a port another process already holds
- **THEN** it exits 1 with an `io` error whose detail names `127.0.0.1:<port>`

### Requirement: Single Instance per Home
Only one service SHALL run per home. It SHALL hold an exclusive lock on `<home>/service.lock` for its whole life; a second start SHALL exit with `AlreadyRunning`.

#### Scenario: Second service (`second_service_refuses_to_start`)
- **WHEN** a service is running and a second one starts on the same home
- **THEN** the second exits with `AlreadyRunning` and the first keeps running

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

### Requirement: Socket Path Length Limit
If the socket path would be longer than macOS allows (103 bytes plus the terminator), the service SHALL fail with `SocketPathTooLong` naming the length and the limit 103.

#### Scenario: Deep home (`long_home_path_fails_with_named_limit`)
- **WHEN** `AGENT_OFFICE_HOME` is deep enough that the socket path exceeds 103 bytes
- **THEN** the service fails with `SocketPathTooLong{len, max: 103}`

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

### Requirement: Test Overrides
The timing overrides `AGENT_OFFICE_SWEEP_MS` (the lease sweep), `AGENT_OFFICE_PING_TIMEOUT_MS` (`status`) and `AGENT_OFFICE_RECONNECT_MS` (`wait`'s reconnect window) SHALL be read in every build and are intended for tests; they change timings, not behaviour. `AGENT_OFFICE_LEASE_MS` is reserved and not yet read. Test hooks SHALL be switched on only by `AGENT_OFFICE_TEST_HOOKS=1` and only in debug builds.

#### Scenario: Release build ignores test hooks (`test_hooks_are_off_in_release_builds`)
- **WHEN** a release build starts with `AGENT_OFFICE_TEST_HOOKS=1`
- **THEN** no test hook is active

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

### Requirement: Launchd Uninstall
`agent-office service uninstall` SHALL boot out the service and remove the plist, the `~/.local/bin/agent-office` symlink only if it points to `<home>/bin/agent-office`, and from `<home>/bin` only `agent-office` and install's temp files, then `<home>/bin` itself if that leaves it empty, and any work folders a cut-short plugin write left (`claude-plugin.tmp-<pid>`); `<home>/claude-plugin/` itself is kept. It SHALL never delete the database or anything else that isn't its own.

#### Scenario: Uninstall keeps your data (manual check, task 7.6)
- **WHEN** `service uninstall` runs after an install with published pages
- **THEN** the plist, our symlink and `<home>/bin` are gone, and the database is still in the home

#### Scenario: Someone else's symlink (code-review check; `uninstall_leaves_a_link_that_points_elsewhere`)
- **WHEN** `~/.local/bin/agent-office` points somewhere other than `<home>/bin/agent-office`
- **THEN** uninstall leaves it in place

### Requirement: Installer Tests Stay Off the Real System
Automated tests SHALL NOT call `launchctl` and SHALL NOT write under the real `~/Library` or `~/.local/bin`; the plist SHALL be produced by a pure render step that tests call directly.

#### Scenario: Plist test is pure (`plist_has_label_runatload_keepalive_throttle_and_logs`)
- **WHEN** the launchd tests run
- **THEN** they check the rendered plist text without running `launchctl` or touching the real home folders

### Requirement: Foreground Run
`agent-office service run` SHALL run the service in the foreground. It SHALL exit 0 when stopped by SIGTERM or SIGINT, 75 when it stops to restart into an installed update (see `self-update`), and 1 when it fails.

#### Scenario: Run in the foreground (`second_service_refuses_to_start`; every service test spawns `service run`)
- **WHEN** `service run` is started in a shell
- **THEN** the service runs until stopped, holding the lock

#### Scenario: Update restart exit code (`update_cli_delegates_to_running_service`)
- **WHEN** the service passes an install's gate and swaps in the new files
- **THEN** `service run` exits 75

### Requirement: Lock-Based Status
`service status` SHALL print `{"state", "pid"}`, plus `"version"` when `/ping` answered. The service is alive if a write-lock probe (`fcntl(F_GETLK)`) over the whole of `service.lock` reports a conflict; the probe takes no lock. If alive, `/ping` gets 10 s: an answer is "running", a timeout "running (slow)"; never "not running" while the lock is held. The pid is for display only.

#### Scenario: No lock holder (`status_without_lock_holder_is_not_running`)
- **WHEN** no process holds the lock, even with a stale `service.json` whose pid has been reused
- **THEN** status is "not running"

#### Scenario: Lock and ping ok (`status_with_lock_and_ping_ok_is_running`)
- **WHEN** the lock is held and `/ping` answers
- **THEN** status is "running"

#### Scenario: Lock and slow ping (`status_with_lock_and_slow_ping_is_running_slow`)
- **WHEN** the lock is held and `/ping` does not answer within its timeout
- **THEN** status is "running (slow)"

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

### Requirement: Runner and Notifier Test Hooks
These overrides SHALL be test hooks (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only): `AGENT_OFFICE_RESUME_PROGRAM`, `AGENT_OFFICE_OSASCRIPT` and `AGENT_OFFICE_NOTIFIER` (program paths), and `AGENT_OFFICE_RUN_QUIET_MS`, `AGENT_OFFICE_RUN_SETTLE_MS`, `AGENT_OFFICE_RUN_GAP_MS`, `AGENT_OFFICE_RUN_CAP_MS`, `AGENT_OFFICE_RUN_GRACE_MS`, `AGENT_OFFICE_RUN_RENEW_MS` and `AGENT_OFFICE_RUN_SPAWN_DELAY_MS` (timings). So SHALL the update hooks listed in `self-update`.

#### Scenario: Run limits can't be loosened without test hooks (`run_overrides_need_test_hooks`)
- **WHEN** the runner's config is built from variables that set `AGENT_OFFICE_RUN_GAP_MS=1` and `AGENT_OFFICE_RESUME_PROGRAM`, with test hooks off
- **THEN** it has the 300,000 ms gap and no program override, while the same variables with test hooks on give a 1 ms gap and the override

#### Scenario: Update timings can't change without test hooks (`update_overrides_need_test_hooks`)
- **WHEN** the update config is built from variables that set `AGENT_OFFICE_UPDATE_CHECK_MS=1` and `AGENT_OFFICE_TEST_FEED_URL`, with test hooks off
- **THEN** it has the 6-hour interval and the GitHub feed over HTTPS, while the same variables with test hooks on give 1 ms and the test feed

### Requirement: Notifier Bundle Install
`service install` SHALL copy `AgentOfficeNotifier.app` from `<exe dir>/../notifier/`, when present, to a temp name in `<home>` and rename it into place; with none present, or when the copy fails, it SHALL warn once and go on. `service uninstall` SHALL remove `<home>/AgentOfficeNotifier.app` and its leftover `.AgentOfficeNotifier.app.<pid>.tmp` and `.old` copies, and nothing else of the home besides the plugin work folders (Launchd Uninstall).

#### Scenario: Notifier placed (`install_places_notifier_bundle_by_rename`)
- **WHEN** install's file step runs against test targets with a notifier bundle beside the binary, and again with none
- **THEN** the first leaves `<home>/AgentOfficeNotifier.app` with the bundle's files, and the second warns once and leaves the earlier bundle alone

#### Scenario: Copy fails (`install_goes_on_when_notifier_copy_fails`)
- **WHEN** install's file step runs with a notifier bundle beside the binary that can't be read
- **THEN** it warns once, installs the binary and bootstraps the service, and leaves the earlier bundle and no temp copy

#### Scenario: Notifier removed (`uninstall_removes_notifier_bundle_only`)
- **WHEN** uninstall's file step runs against test targets holding the notifier bundle and the database
- **THEN** the bundle is gone and the database is still there

### Requirement: Notifier Registered With LaunchServices
`service install` SHALL ask LaunchServices to register `<home>/AgentOfficeNotifier.app` again each time it places a new copy, so notifications use the helper's current icon; a failed registration SHALL be one warning, and install SHALL go on. `service uninstall` SHALL ask LaunchServices to forget the helper before removing it, ignoring errors. Both SHALL go through the installer's fakeable system-call trait, with arguments passed directly, never through a shell.

#### Scenario: Registered after the copy (`install_registers_the_new_notifier_with_launchservices`)
- **WHEN** install's file step runs with a notifier bundle beside the binary
- **THEN** it asks to register `<home>/AgentOfficeNotifier.app` after the new copy is in place, before the service is bootstrapped

#### Scenario: Registration fails (`install_warns_and_goes_on_when_registration_fails`)
- **WHEN** the registration call fails
- **THEN** install warns once, keeps the new helper and bootstraps the service

#### Scenario: No helper, no registration (`install_without_a_notifier_registers_nothing`)
- **WHEN** install runs with no notifier bundle beside the binary
- **THEN** it asks to register nothing

#### Scenario: Forgotten on uninstall (`uninstall_unregisters_the_notifier_before_removing_it`)
- **WHEN** uninstall's file step runs against test targets holding the notifier bundle
- **THEN** it asks to unregister the bundle before removing it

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

### Requirement: Notifier Bundle Version
Every notifier build SHALL set `CFBundleVersion` to the commit count of its own full clone of this repo, a build number that only grows. A build with `AGENT_OFFICE_VERSION` SHALL also set `CFBundleShortVersionString` to its MAJOR.MINOR.PATCH and `AgentOfficeVersion` to the whole version, and SHALL fail when it can't count; a build without it SHALL warn and keep the plist's version.

#### Scenario: Stamped build (`stamped_notifier_bundle_version_is_the_commit_count`)
- **WHEN** the notifier's plist is stamped with `AGENT_OFFICE_VERSION=0.1.0-pre.7` in a full clone
- **THEN** `CFBundleVersion` is the commit count (above `1`), `CFBundleShortVersionString` is `0.1.0` and `AgentOfficeVersion` is `0.1.0-pre.7`

#### Scenario: Source build (`unstamped_notifier_bundle_version_is_the_commit_count`)
- **WHEN** the notifier's plist is stamped without `AGENT_OFFICE_VERSION` in a full clone
- **THEN** `CFBundleVersion` is the commit count

#### Scenario: Outside the repo (`notifier_stamp_outside_the_repo_fails_only_when_stamped`)
- **WHEN** the stamp runs on a copy of the script and plist outside any clone of this repo
- **THEN** with `AGENT_OFFICE_VERSION` set it fails, and without it it succeeds and `CFBundleVersion` stays `1`

### Requirement: Schema-5 Rollback Fixture
The repo SHALL keep `crates/ao-core/tests/fixtures/rollback_v6.sql`, a tested record of going back to schema 5: it deletes block pages with every row that refers to them, rebuilds `pages` with the schema-5 type check and sets `user_version` to 5. It is not a supported downgrade.

#### Scenario: Rollback fixture restores schema 5 (`rollback_v6_fixture_restores_v5_schema`)
- **WHEN** a version-6 database holding an options page and a blocks page with versions, state and answers has the fixture run on it
- **THEN** its schema version is 5, its `pages` table matches a fresh version-5 one, the options page and its rows are unchanged, nothing of the blocks page is left, and `PRAGMA foreign_key_check` is empty

### Requirement: Replies Table Migration
Migration 8 SHALL add the `replies` table and its indexes as a plain migration, in the same transaction as any other pending plain migration, with no table rebuild and no backup file. Every existing row SHALL read back unchanged. The number is the migration's position in the list, so it is fixed when the change merges (design, Ordering and Overlap).

#### Scenario: Replies table added (`migration_adds_replies_table`)
- **WHEN** a database at the version before migration 8 (version 7), holding a page and a message, is opened
- **THEN** the schema version is 9, every earlier row reads back unchanged, `replies` exists with its columns, its unique client id per page, both indexes and its foreign keys to `pages` and `answers`, `PRAGMA foreign_key_check` is empty, and no `.pre-v8` file exists

### Requirement: Update Tables Migration
Migration 9 SHALL add the `update_setting` and `update_state` tables, each holding one row, as a plain migration, in the same transaction as any other pending plain migration, with no table rebuild and no backup file. Every existing row SHALL read back unchanged. The number is the migration's position in the list, so it is fixed when the change merges (AGENTS.md, Migration Numbers).

#### Scenario: Update tables added (`migration_0009_adds_update_tables`)
- **WHEN** a database at version 8, holding a page and a reply, is opened
- **THEN** the schema version is 9, every earlier row reads back unchanged, `update_setting` holds one row with mode `notify` and a NULL channel, `update_state` holds one row with `installing_json` NULL, `PRAGMA foreign_key_check` is empty, and no `.pre-v9` file exists
