## MODIFIED Requirements

### Requirement: User-Scope Install
The plugin SHALL be installed at user scope, from the main checkout until the marketplace is moved, then from `<home>/claude-plugin` (the README's Moving the Plugin Marketplace; `service install` writes that folder). The README SHALL say to remove a project-scope copy first, give the user-scope marketplace and install commands, and give the refresh after a merge that changes `plugin/` (a marketplace update, then a plugin update); the scenario names the exact commands.

#### Scenario: README install steps (`readme_gives_user_scope_install`)
- **WHEN** a test reads `README.md`
- **THEN** it contains `claude plugin uninstall agent-office@agent-office --scope project`, `claude plugin marketplace add`, `claude plugin install agent-office@agent-office --scope user`, `claude plugin marketplace update agent-office` and `claude plugin update agent-office@agent-office --scope user`, and doesn't contain `claude plugin install agent-office@agent-office --scope project`

## ADDED Requirements

### Requirement: Plugin Installed From the Binary
The binary SHALL carry the plugin. `service install` SHALL write it, with a one-plugin marketplace named `agent-office`, into `<home>/claude-plugin/`, with the plugin's `version` set to the binary's version, replacing any earlier copy in one step.

#### Scenario: Plugin written at the binary's version (`install_writes_plugin_at_binary_version`)
- **WHEN** `service install` runs
- **THEN** `<home>/claude-plugin/.claude-plugin/marketplace.json` names `agent-office`, `<home>/claude-plugin/plugin/` holds every plugin file, and its `plugin.json` `version` equals the binary's version

### Requirement: Plugin Refresh After Install
Once the service has started, when `claude` is on the `PATH` the install saw, `service install` SHALL run `claude plugin marketplace update agent-office` and `claude plugin update agent-office@agent-office --scope user`. A missing `claude`, a failure or a run past 60 seconds SHALL be a warning, never an install failure.

#### Scenario: Refresh failure only warns (`install_warns_when_plugin_refresh_fails`)
- **WHEN** `claude` is missing from `PATH` or a refresh command fails
- **THEN** the install succeeds and its report carries a warning naming the step
