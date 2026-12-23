## ADDED Requirements

### Requirement: Idle, Not Listening
An idle session that has had no connected wait for more than 10 seconds SHALL show an unplugged icon in the dot's place: in the header with the words "Idle, not listening", and alone in the rows and cards of open pages, named "Agent idle, not listening" with that name as its tooltip. The 10 seconds SHALL count from the later of `not_listening_since_ms` and `last_hook_ms`, and end on time from the shared timer. A working or unattended session SHALL never show it.

#### Scenario: Nothing listening (`idle_session_without_a_wait_shows_unplugged`)
- **WHEN** an idle session has had no wait for 11 seconds, and its page, not closed, is open in one tab and listed in another as a row and as a card
- **THEN** the header shows the unplugged icon and "Idle, not listening", the row and the card show the icon named "Agent idle, not listening" with that tooltip, and the page card says "Idle, not listening"

#### Scenario: Follows the wait (`indicator_follows_the_wait_live`)
- **WHEN** a page reads "Idle, not listening", a wait for its session connects, and that wait then ends
- **THEN** without a reload it reads "Idle" as soon as the wait connects, still reads "Idle" 5 seconds after it ends, and reads "Idle, not listening" 11 seconds after

#### Scenario: Working and unattended sessions (`only_an_idle_session_reads_not_listening`)
- **WHEN** a session with no wait for an hour is shown with a busy turn, then with an open run, then with neither and its last hook an hour ago
- **THEN** it reads Working, Running Unattended, and Idle, Not Listening

#### Scenario: The end of a turn (`ten_seconds_count_from_the_last_hook_too`)
- **WHEN** a session whose last wait ended 20 minutes ago ends its turn, with no wait connected
- **THEN** it reads Idle for 10 seconds after that last hook and then Idle, Not Listening

#### Scenario: Service restart (`restart_with_a_wait_running_stays_idle`)
- **WHEN** the service restarts while `agent-office wait` runs for an idle session whose page is open
- **THEN** once `wait` has reconnected the page reads "Idle", and still does 11 seconds later

### Requirement: Closed Pages Keep the Dot in Lists
As the one exception to "Agent Indicator", in the row and the card of a closed page a session that isn't listening SHALL show the plain idle dot, named "Agent idle". The closed page's header and page card SHALL still say "Idle, not listening", and Working and Running Unattended SHALL show as for any page.

#### Scenario: A closed page and an open one (`closed_pages_keep_the_dot_in_lists`)
- **WHEN** an idle session with no wait for 11 seconds owns an open page and a closed one, and the list, the cards, the closed page's page card and the closed page itself are viewed
- **THEN** only the open page's row and card show the unplugged icon, the closed page's row and card show the dot named "Agent idle", and its page card and header say "Idle, not listening"

## MODIFIED Requirements

### Requirement: Agent Indicator
The page header and each list row SHALL show the owning session's live state: Running Unattended while it has an open run, else Working while its turn is busy, else Idle or "Idle, not listening". The mark is a dot, or the unplugged icon when not listening. The header adds words; a row's name and tooltip are "Agent working", "Running unattended", "Agent idle" or "Agent idle, not listening". A busy turn SHALL end 30 minutes after `last_hook_ms` with no new event, by one shared timer, not polling.

#### Scenario: Follows the turn (`agent_indicator_follows_turn_live`)
- **WHEN** a page is open and listed in a second tab, and its session sends the signals `prompt` and then `stop_idle`
- **THEN** both tabs show Working and then Idle, without a reload (the header by its word, the row by its agent cell's name)

#### Scenario: Stale busy turn (`busy_turn_reads_idle_after_30_minutes_without_event`)
- **WHEN** the indicator is shown for a busy turn whose last hook was 29 minutes ago, its session has a wait connected, and 2 minutes pass with no event
- **THEN** it reads Working and then Idle
