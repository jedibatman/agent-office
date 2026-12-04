# Spec Delta: CLI

## ADDED Requirements

### Requirement: Open Command
`agent-office open [<page-id>] [--print]` SHALL ask the service for a pairing code over the socket, build `http://127.0.0.1:<port>/#pair=<code>` (or `/pages/<page-id>#pair=<code>`) with the port from `service.json`, open it in the default browser and print `{"opened": true}`. It SHALL need no session. A page id outside `[a-z0-9-]{1,64}` SHALL exit 2. The usual exit codes apply.

#### Scenario: Bad page id (`open_bad_page_id_exits_2`)
- **WHEN** `agent-office open 'Bad Id'` runs
- **THEN** it exits 2 and asks the service for nothing

#### Scenario: Service down (`open_exits_4_when_service_unreachable`)
- **WHEN** `agent-office open` runs with no service
- **THEN** it exits 4

### Requirement: Print Flag in Debug Builds Only
In debug builds only, `open --print` SHALL launch nothing and print `{"url"}` instead. A release build SHALL have no `--print`, so a live code is never printed where an agent's transcript keeps it.

#### Scenario: Print the pairing URL (`open_print_prints_pairing_url`)
- **WHEN** `agent-office open plan-1 --print` runs against a running service
- **THEN** it prints `{"url": "http://127.0.0.1:<port>/pages/plan-1#pair=<43 characters>"}` and launches nothing

#### Scenario: No print in release (`open_print_is_absent_in_release`)
- **WHEN** a release build runs `agent-office open --print`
- **THEN** it exits 2 as an unknown argument and asks the service for nothing

### Requirement: Pairing URL Never in Process Arguments
`open` SHALL start the browser by running `/usr/bin/osascript -` with `open location "<url>"` written to its stdin, so the code never appears in any process's arguments. A launcher failure SHALL exit 1.

#### Scenario: Code stays off the command line (`open_passes_url_on_stdin_not_argv`)
- **WHEN** `agent-office open` launches the browser, with the launcher replaced by a test double that records its arguments and stdin
- **THEN** the arguments are exactly `-` and the URL is only on stdin
