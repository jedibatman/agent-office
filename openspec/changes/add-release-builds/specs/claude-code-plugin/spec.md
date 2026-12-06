## ADDED Requirements

### Requirement: Plugin Installed From the Binary
The binary SHALL carry the plugin. `service install` SHALL write it, with a one-plugin marketplace named `agent-office`, into `<home>/claude-plugin/`, with the plugin's `version` set to the binary's version, replacing any earlier copy in one step.

#### Scenario: Plugin written at the binary's version (`install_writes_plugin_at_binary_version`)
- **WHEN** `service install` runs
- **THEN** `<home>/claude-plugin/.claude-plugin/marketplace.json` names `agent-office`, `<home>/claude-plugin/plugin/` holds every plugin file, and its `plugin.json` `version` equals the binary's version

### Requirement: Plugin Refresh After Install
After writing the plugin, when `claude` is on the `PATH` the install saw, `service install` SHALL run `claude plugin marketplace update agent-office` and `claude plugin update agent-office@agent-office --scope user`. A missing `claude`, a failure or a run past 60 seconds SHALL be a warning, never an install failure.

#### Scenario: Refresh failure only warns (`install_warns_when_plugin_refresh_fails`)
- **WHEN** `claude` is missing from `PATH` or a refresh command fails
- **THEN** the install succeeds and its report carries a warning naming the step

### Requirement: Hooks Tolerate Unknown Events
`agent-office hook` SHALL exit 0 with no output on stdout for an event name it doesn't know, so a newer plugin never blocks prompts under an older binary.

#### Scenario: Unknown event (`hook_unknown_event_exits_zero`)
- **WHEN** `agent-office hook session-end` runs
- **THEN** it exits 0 and prints nothing on stdout
