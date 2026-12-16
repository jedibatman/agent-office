## ADDED Requirements

### Requirement: Service Stop Command
`agent-office service stop` SHALL boot the service's LaunchAgent job out and wait up to 5 s for it to unload, printing `{"stopped": true}`, or `{"stopped": false}` when the job wasn't loaded. It SHALL leave the menu job alone. A bootout that fails while the job is loaded SHALL exit 1.

#### Scenario: Stop (`service_stop_boots_out_and_waits`)
- **WHEN** `launchd::stop` runs with a fake `Launchctl` whose service job is loaded and unloads after two polls
- **THEN** it booted out the service's label only, polled until unloaded, and reports stopped

#### Scenario: Printed (`service_stop_prints_stopped`)
- **WHEN** `agent-office service stop` runs with the `launchctl` stand-in reporting the job loaded, then unloaded
- **THEN** it prints `{"stopped": true}` and exits 0

#### Scenario: Bootout fails (`service_stop_bootout_failure_exits_1`)
- **WHEN** the stand-in fails the bootout while the job is loaded
- **THEN** it exits 1

#### Scenario: Not loaded (`service_stop_when_not_loaded_reports_false`)
- **WHEN** the job isn't loaded
- **THEN** it reports not stopped, calls no bootout and succeeds

### Requirement: Service Start Command
`agent-office service start` SHALL bootstrap the service plist when the service job isn't loaded and `kickstart` it when it is; then load the menu job when it isn't loaded (as the service does at start) and `kickstart` it without `-k`; then wait up to 15 s for `/ping`, printing `{"state": "running", "version"}`. A missing service plist SHALL exit 1 with a detail saying to run `agent-office service install`; a failed launchctl call for the service SHALL exit 1, while one for the menu job SHALL only print `{"warning": <code>}` on stderr; no `/ping` answer in time SHALL exit 4.

#### Scenario: Unloaded (`service_start_bootstraps_when_unloaded`)
- **WHEN** `launchd::start` runs with the service job not loaded
- **THEN** the service plist is bootstrapped and not kickstarted

#### Scenario: Loaded (`service_start_kickstarts_when_loaded`)
- **WHEN** the service job is loaded
- **THEN** it is kickstarted and not bootstrapped

#### Scenario: Menu brought back (`service_start_loads_and_kickstarts_menu`)
- **WHEN** the menu job is loaded but not running after a Quit
- **THEN** it is kickstarted without kill

#### Scenario: Not installed (`service_start_without_plist_exits_1`)
- **WHEN** no service plist exists
- **THEN** the command exits 1 naming `agent-office service install` and calls no launchctl verb

#### Scenario: Printed (`service_start_prints_running_version`)
- **WHEN** `agent-office service start` runs against a running test service with the stand-in
- **THEN** it prints `{"state": "running", "version"}` with the service's version and exits 0

#### Scenario: No answer (`service_start_ping_timeout_exits_4`)
- **WHEN** no service answers `/ping` within the wait (shortened under test hooks)
- **THEN** it exits 4

### Requirement: Menu Command
`agent-office menu` SHALL load the menu job when it isn't loaded and `kickstart` it without `-k`, so a running menu is left alone, and print `{"menu": "started"}`.

#### Scenario: Menu (`menu_command_loads_and_kickstarts_without_kill`)
- **WHEN** `launchd::start_menu` runs with the menu job loaded, and again with it not loaded
- **THEN** the first kickstarts without kill; the second bootstraps then kickstarts

#### Scenario: Printed (`menu_command_prints_started`)
- **WHEN** `agent-office menu` runs with the stand-in
- **THEN** it prints `{"menu": "started"}` and exits 0

## MODIFIED Requirements

### Requirement: Open Command
`agent-office open [<page-id>] [--waiting] [--print]` SHALL ask the service for a pairing code over the socket, build `http://127.0.0.1:<port>/#pair=<code>` (or `/pages/<page-id>#pair=<code>`, or with `--waiting` `/waiting#pair=<code>`) with the port from `service.json`, open it in the default browser and print `{"opened": true}`. It SHALL need no session. A page id outside `[a-z0-9-]{1,64}`, or a page id with `--waiting`, SHALL exit 2. The usual exit codes apply.

#### Scenario: Bad page id (`open_bad_page_id_exits_2`)
- **WHEN** `agent-office open 'Bad Id'` runs
- **THEN** it exits 2 and asks the service for nothing

#### Scenario: Service down (`open_exits_4_when_service_unreachable`)
- **WHEN** `agent-office open` runs with no service
- **THEN** it exits 4

#### Scenario: Waiting URL (`open_print_waiting_targets_waiting_view`)
- **WHEN** a debug build runs `agent-office open --waiting --print`
- **THEN** it prints `http://127.0.0.1:<port>/waiting#pair=` followed by a 43-character code

#### Scenario: Not with a page (`open_waiting_with_page_id_exits_2`)
- **WHEN** `agent-office open some-page --waiting` runs
- **THEN** it exits 2 and asks the service for nothing
