## MODIFIED Requirements

### Requirement: Publish Command
`agent-office publish --id <id> --type <type> --title <t> --data <file|-> [--state <file>] [--create-only] [--request-unattended]` SHALL publish the page and print `{"id", "version", "took_over_from", "url"}` (see Publish Prints the Page Link). `--request-unattended` SHALL request unattended reopen for the published version only; a publish without it SHALL clear any earlier request.

#### Scenario: Prints the version (`publish_prints_version`)
- **WHEN** an agent publishes a new page
- **THEN** it prints the id, version 1, `took_over_from` and `url`

#### Scenario: Unattended request is recorded (`publish_request_unattended_records_requested_version`)
- **WHEN** an agent publishes with `--request-unattended`
- **THEN** the page records the published version as the unattended-requested version and reads `unattended_requested: true`

#### Scenario: A plain republish clears it (`publish_without_flag_clears_unattended_request`)
- **WHEN** the agent publishes the same page again without `--request-unattended`
- **THEN** the page reads `unattended_requested: false`

#### Scenario: Create-only conflict (`publish_create_only_conflict_exits_3_with_exists`)
- **WHEN** an agent publishes with `--create-only` to an existing page id
- **THEN** it exits 3 with the `Exists` code


## ADDED Requirements

### Requirement: Publish Prints the Page Link
`publish`'s `url` SHALL be `http://127.0.0.1:<port>/pages/<id>`, with the port read from `service.json` after the service accepted the publish. If that file can't be read or parsed, `url` SHALL be `null` and the command SHALL still exit 0. It SHALL never hold a pairing code.

#### Scenario: Page link (`publish_prints_page_url`)
- **WHEN** an agent publishes page `p1` while the service listens on port P
- **THEN** `url` is `http://127.0.0.1:P/pages/p1` and contains no `#pair=`

#### Scenario: No service file (`publish_url_is_null_without_service_json`)
- **WHEN** `service.json` is removed while the service runs and an agent publishes
- **THEN** the page is published, `url` is `null`, and the command exits 0
