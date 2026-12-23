## ADDED Requirements

### Requirement: Idle, Not Listening
An idle session that has had no connected wait for more than 10 seconds SHALL show an unplugged icon in the dot's place: in the header with the words "Idle, not listening", and alone in rows and cards, named "Agent idle, not listening" with that name as its tooltip (an undelivered answer changes these words). The 10 seconds SHALL count from the later of `not_listening_since_ms` and `last_hook_ms`, and end on time from the shared timer. A working or unattended session SHALL never show it.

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

### Requirement: Undelivered Answers Add a Warning
Where a session shows as not listening and the page holds an answer, message or comment not yet delivered to it, the icon SHALL carry a yellow warning triangle on its corner, with the words "Not listening, answer not delivered" in the header and page card, and the name and tooltip "Agent not listening, answer not delivered" in rows and cards. The icon SHALL sit at the same point with and without the warning. A working or unattended session SHALL never show the warning.

#### Scenario: An answer gets stuck and is delivered (`undelivered_answer_adds_a_warning`)
- **WHEN** an idle session with no wait for 11 seconds owns two open pages, the owner answers one, and the session then takes the answer
- **THEN** without a reload that page's row, card, page card and header show the icon with the warning and its words until the answer is taken, the other page's never do, and both rows' icons sit at the same horizontal place throughout

#### Scenario: Only a session that isn't listening (`page_indicator_changes_only_not_listening`)
- **WHEN** each state of a session is shown for a page with and without an undelivered answer, closed and not
- **THEN** only not listening changes: to the warning with an undelivered answer, else to idle in the lists for a closed page

### Requirement: Closed Pages Keep the Dot in Lists
As the one exception to "Agent Indicator", in the row and the card of a closed page with nothing undelivered a session that isn't listening SHALL show the plain idle dot, named "Agent idle". The closed page's header and page card SHALL still say "Idle, not listening", and Working and Running Unattended SHALL show as for any page.

#### Scenario: Closed pages and an open one (`closed_pages_keep_the_dot_in_lists`)
- **WHEN** an idle session with no wait for 11 seconds owns an open page, a closed one and a closed one with an undelivered message, and the list, the cards, the first closed page's page card and that page itself are viewed
- **THEN** the open page's row and card show the unplugged icon, the first closed page's show the dot named "Agent idle" while its page card and header say "Idle, not listening", and the second closed page's row and card show the icon with the warning

## MODIFIED Requirements

### Requirement: Agent Indicator
The page header and each list row SHALL show its session's live state: Running Unattended while a run is open, else Working while its turn is busy, else Idle or not listening. The mark SHALL be a dot, or the unplugged icon when not listening. The header SHALL add words; a row's mark SHALL be named "Agent working", "Running unattended", "Agent idle" or a not-listening name, also its tooltip. A busy turn SHALL end 30 minutes after `last_hook_ms` with no event, by one shared timer, never polling.

#### Scenario: Follows the turn (`agent_indicator_follows_turn_live`)
- **WHEN** a page is open and listed in a second tab, and its session sends the signals `prompt` and then `stop_idle`
- **THEN** both tabs show Working and then Idle, without a reload (the header by its word, the row by its agent cell's name)

#### Scenario: Stale busy turn (`busy_turn_reads_idle_after_30_minutes_without_event`)
- **WHEN** the indicator is shown for a busy turn whose last hook was 29 minutes ago, its session has a wait connected, and 2 minutes pass with no event
- **THEN** it reads Working and then Idle
