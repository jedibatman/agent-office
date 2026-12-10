## MODIFIED Requirements

### Requirement: Agent Indicator
The page header and each list row SHALL show the owning session's state, live: Running Unattended while it has an open run, else Working while its turn is busy, else Idle. The header SHALL show a dot with its word; a row SHALL show a dot named "Agent working", "Running unattended" or "Agent idle", with that name as its tooltip. A busy turn SHALL read Idle 30 minutes after `last_hook_ms` with no new event, from one shared timer, never by polling.

#### Scenario: Follows the turn (`agent_indicator_follows_turn_live`)
- **WHEN** a page is open and listed in a second tab, and its session sends the signals `prompt` and then `stop_idle`
- **THEN** both tabs show Working and then Idle, without a reload (the header by its word, the row by its agent cell's name)

#### Scenario: Stale busy turn (`busy_turn_reads_idle_after_30_minutes_without_event`)
- **WHEN** the indicator is shown for a busy turn whose last hook was 29 minutes ago, and 2 minutes pass with no event
- **THEN** it reads Working and then Idle
