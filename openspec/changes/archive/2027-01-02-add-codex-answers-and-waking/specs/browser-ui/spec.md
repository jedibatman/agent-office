## MODIFIED Requirements

### Requirement: Idle, Not Listening
An idle session that has not been listening (`not_listening_since_ms`) for more than 10 seconds SHALL show an unplugged icon in the dot's place: in the header with the words "Idle, not listening", and alone in rows and cards, with the name and tooltip "Agent idle, not listening" (an undelivered answer changes these words). The 10 seconds SHALL count from the later of that time and `last_hook_ms`, and end by the shared timer. A working or unattended session SHALL never show it.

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

#### Scenario: A session the service wakes (`session_the_service_wakes_reads_idle_while_open`)
- **WHEN** the page of an idle Codex session with no wait is opened while the session is open, and again 11 seconds after it closed
- **THEN** it reads "Idle", and then "Idle, not listening"
