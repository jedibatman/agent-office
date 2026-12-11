## MODIFIED Requirements

### Requirement: Open Command
`agent-office open [<page-id>] [--print]` SHALL ask the service for a pairing code over the socket, build `http://127.0.0.1:<port>/#pair=<code>` (or `/pages/<page-id>#pair=<code>`) with the port from `service.json`, open it in the default browser and print `{"opened": true}`. It SHALL need no session. A page id outside `[a-z0-9-]{1,64}` SHALL exit 2. The usual exit codes apply. With `--updates` it SHALL open `/settings/updates#pair=<code>` instead; `--updates` with a page id SHALL exit 2.

#### Scenario: Bad page id (`open_bad_page_id_exits_2`)
- **WHEN** `agent-office open 'Bad Id'` runs
- **THEN** it exits 2 and asks the service for nothing

#### Scenario: Service down (`open_exits_4_when_service_unreachable`)
- **WHEN** `agent-office open` runs with no service
- **THEN** it exits 4

#### Scenario: Updates target (`open_updates_print_prints_settings_url`)
- **WHEN** `agent-office open --updates --print` runs against a running service in a debug build
- **THEN** it prints `{"url": "http://127.0.0.1:<port>/settings/updates#pair=<43 characters>"}` and launches nothing

#### Scenario: Page id and updates together (`open_updates_with_page_id_exits_2`)
- **WHEN** `agent-office open plan-1 --updates` runs
- **THEN** it exits 2 and asks the service for nothing
