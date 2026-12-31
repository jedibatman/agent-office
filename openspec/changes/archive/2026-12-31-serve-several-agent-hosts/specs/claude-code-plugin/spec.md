## MODIFIED Requirements

### Requirement: Plugin Installed From the Binary
The binary SHALL carry the plugin. `service install` SHALL write it, with a one-plugin marketplace named `agent-office`, into `<home>/claude-plugin/`, with the plugin's `version` set to the binary's version, replacing any earlier copy in one step. The installed service SHALL also rewrite and refresh it at start when the version there differs (see `self-update`).

#### Scenario: Plugin written at the binary's version (`install_writes_plugin_at_binary_version`)
- **WHEN** `service install` runs
- **THEN** `<home>/claude-plugin/.claude-plugin/marketplace.json` names `agent-office`, `<home>/claude-plugin/plugin/` holds every plugin file, and its `plugin.json` `version` equals the binary's version

#### Scenario: Installed version read (`installed_version_reads_plugin_json`)
- **WHEN** `<home>/claude-plugin/plugin/.claude-plugin/plugin.json` carries version `0.1.0-pre.9`, and then the folder is missing
- **THEN** `HostTools::integration_version` returns `Some("0.1.0-pre.9")`, then `None`

#### Scenario: Brought to version at start (`start_rewrites_plugin_when_version_differs`)
- **WHEN** the installed binary starts and `<home>/claude-plugin/` holds a plugin of another version
- **THEN** the plugin is rewritten at the binary's version and Claude Code is asked to refresh it
