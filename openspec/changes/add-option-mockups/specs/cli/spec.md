## ADDED Requirements

### Requirement: Asset Command
`agent-office asset add <FILE|->` SHALL read the file, or stdin for `-`, send its bytes to `POST /assets` and print the reply as one JSON line, `{"asset", "media_type", "width", "height", "bytes", "existing"}`. It needs no session. A file that can't be read SHALL be a usage error (exit 2) naming the argument, never its contents; a file over 2 MiB SHALL exit 3 with `too_large` without being sent; a refusal SHALL exit 3 with `{code}` on stderr, as Exit Codes and Output says.

#### Scenario: Add prints the id (`asset_add_prints_the_id`)
- **WHEN** an agent runs `agent-office asset add mock.png` on a 300 by 200 PNG, then pipes the same file to `agent-office asset add -`
- **THEN** both exit 0 and print the file's SHA-256, `image/png`, its sides and size, the second with `existing: true`

#### Scenario: Refused or unreadable (`asset_add_refusals_exit_codes`)
- **WHEN** `asset add` is given a missing file, a text file, and a 3 MiB file
- **THEN** it exits 2 naming the argument, exits 3 with `{"code": "invalid_data"}` on stderr, and exits 3 with `{"code": "too_large"}` without contacting the service

#### Scenario: Upload, then publish (`asset_add_then_publish_options_with_mockups`)
- **WHEN** an agent adds two PNGs, publishes an options page whose two options each name one of them with `alt`, and then publishes a version naming a third id it never added
- **THEN** the first publish exits 0 at version 1, and the second exits 3 with `invalid_data` and a detail naming `questions[0].options[0].images[0].asset`
