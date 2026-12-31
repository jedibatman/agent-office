## MODIFIED Requirements

### Requirement: Integration Brought to Version at Start
At every start, when the running executable is the installed binary (`service-lifecycle`, "Paths and Overrides"), the service SHALL bring to version the integration of each built-in agent host whose binding says it needs writing: write its own and ask that host to refresh it, logging any warnings and without delaying serving. A service run from anywhere else SHALL leave the integrations alone.

#### Scenario: Installed binary rewrites it (`start_rewrites_plugin_when_version_differs`)
- **WHEN** a copy of the built binary in a test app's `Contents/MacOS/` starts as the installed binary, the home's integration carries another version, and a fake host program is on `PATH`
- **THEN** the integration is rewritten at the binary's version and the fake was asked to refresh it

#### Scenario: Dev run leaves it alone (`start_leaves_integration_alone_outside_home_bin`)
- **WHEN** the service starts from the build folder and the home's integration carries another version
- **THEN** the integration is unchanged and no host program runs

## ADDED Requirements

### Requirement: Integrations Are Independent
One host's failed write SHALL skip that host's refresh and no other host's work, in `service install` and at start alike. Claude Code's integration SHALL need writing at start when the installed version differs from the binary's, and never when none is installed.

#### Scenario: One host fails (`integrations_are_written_host_by_host`)
- **WHEN** two fake hosts need their integration written and the first one's write fails
- **THEN** a warning names the first, its refresh doesn't run, and the second is written and refreshed; `service install` reports the same warning and goes on

#### Scenario: Nothing installed (`missing_integration_is_left_alone`)
- **WHEN** the installed binary starts and the home holds no Claude Code integration
- **THEN** none is written and no host program runs
