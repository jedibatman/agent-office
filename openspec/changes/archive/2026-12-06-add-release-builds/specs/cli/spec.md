## ADDED Requirements

### Requirement: Version Flag and Reported Version
`agent-office --version` SHALL print `agent-office <version>`. The service's `/ping` SHALL answer with `version`, and `service status` SHALL include `version` when the service answered.

#### Scenario: Version flag (`version_flag_prints_version`)
- **WHEN** `agent-office --version` runs
- **THEN** it prints `agent-office ` followed by the build's version and exits 0

#### Scenario: Status shows version (`status_reports_running_version`)
- **WHEN** `service status` runs while the service answers
- **THEN** its JSON includes `version` equal to the running service's version

### Requirement: Service Check
`agent-office service check --home <dir>` SHALL open or create the database in `<dir>`, apply migrations, run SQLite's integrity and foreign key checks, and print `version`, `schema` and `integrity: "ok"`, without starting the service. It SHALL refuse with `already_running` when the service lock in `<dir>` is held, and SHALL exit 1 with `{code, detail}` when any step fails.

#### Scenario: Fresh home (`service_check_migrates_empty_home`)
- **WHEN** `service check` runs on an empty folder
- **THEN** it exits 0 and reports the newest schema version

#### Scenario: Live home refused (`service_check_refuses_locked_home`)
- **WHEN** `service check` runs on a home whose lock a service holds
- **THEN** it exits 1 with `already_running` and the database is untouched

#### Scenario: Newer database (`service_check_refuses_newer_schema`)
- **WHEN** the database's schema is newer than the build
- **THEN** it exits 1 with the schema error
