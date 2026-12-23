## ADDED Requirements

### Requirement: Reconnect Address
The Claude Code binding SHALL give a quiet session's address as its desktop session id when the stored reference has that form, and none otherwise.

#### Scenario: Address (`reconnect_address_only_for_desktop_ids`)
- **WHEN** addresses are asked for a desktop id, an empty reference, `local_` alone and `local_a/b`
- **THEN** only the first has one, equal to the id

### Requirement: Reconnect Message
The reconnect message SHALL start `agent-office reconnect` and be fixed text around one Claude Code session id. It SHALL say that the session owns agent-office pages and the service sees no `agent-office wait` running for it, and that if `CLAUDE_CODE_SESSION_ID` is that id the agent starts one with a Bash call with `run_in_background: true`.

#### Scenario: Message text (`reconnect_message_names_only_the_session`)
- **WHEN** the message is made for a session id
- **THEN** it holds that id, `CLAUDE_CODE_SESSION_ID`, `agent-office wait` and `run_in_background`, and differs from another session's message only in the id

### Requirement: Reconnect Message Trusts the Service
The reconnect message SHALL say to start a wait even if the transcript shows an earlier one, and to skip it for an earlier one only when the agent can confirm that one it started since this or an earlier reconnect message is still running.

#### Scenario: Earlier waits don't count (`reconnect_message_trusts_the_service`)
- **WHEN** the message is made for a session id
- **THEN** it holds `even if` and `earlier reconnect message`

### Requirement: Reconnect Message Fits the Session
The reconnect message SHALL say to start no wait when nobody attends the session (`CLAUDE_CODE_SESSION_ATTENDED` is `0`, as in a reopened run). In every session, it SHALL say to carry on with the work of a turn it arrived in the middle of, to end the turn otherwise, and not to resume work that was stopped or cut off earlier.

#### Scenario: Unattended sessions and earlier work (`reconnect_message_fits_the_session`)
- **WHEN** the message is made for a session id
- **THEN** it holds `CLAUDE_CODE_SESSION_ATTENDED`, `in the middle of a turn, carry on with that work`, `otherwise end your turn` and `Don't resume work that was stopped or cut off earlier`

### Requirement: Reconnect Message Never Costs an Answer
The reconnect message SHALL tell the agent, whichever session it is, to act as usual on any agent-office answers delivered during the turn, because the hooks have already marked them taken. Beyond that and the wait it SHALL ask for no other work and no reply. It SHALL hold no title, label, answer or path.

#### Scenario: Limits stated (`reconnect_message_keeps_answers_and_asks_for_nothing_else`)
- **WHEN** the message is made for a session id
- **THEN** it holds `answers delivered during this turn`, `whichever session`, `no other work` and `Don't reply`

### Requirement: Skill Covers Reconnecting Sessions
The skill SHALL say how to reconnect quiet sessions, only when the owner asks: run `agent-office quiet-sessions`; look up each `send_to` in the desktop app's session list, asking for enough rows to hold them all; send the line's `message` unchanged, once, only to a session that is live, not archived, not working and not waiting for the owner's input; and never start, unarchive or resend to one.

#### Scenario: Skill gives the steps (`skill_covers_reconnecting_sessions`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds `agent-office quiet-sessions`, `send_to`, `message`, `only when the owner asks`, `once` and `archived`

### Requirement: Skill Names the App's Session Tools
The skill SHALL name the desktop app's tools a reconnect uses, `list_sessions` (20 rows unless asked for more) and `SendMessage` with `to` set to the `local_` id, and SHALL say: skip and report a session whose `state` is missing; when either tool is missing, report the list and send nothing.

#### Scenario: Skill names the tools (`skill_names_the_apps_session_tools`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds `list_sessions`, `SendMessage`, `limit`, `needs_input` and `send nothing`

### Requirement: Skill Covers the Reconnect Report
The skill SHALL say to run `agent-office quiet-sessions` again about a minute after sending and report by name: a session no longer printed as listening again or with nothing left to wait for; one printed as busy with a later `last_hook_ms` than before as still working; any other it messaged as not responding; and those not reached, with their pages and why. `moved_on` SHALL read as another conversation having used that desktop session since.

#### Scenario: Skill gives the report (`skill_covers_the_reconnect_report`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds `about a minute`, `nothing left to wait for`, `last_hook_ms`, `didn't respond`, `no_address` and `moved_on`

### Requirement: Skill Covers Rows That Mislead
The skill SHALL say that a messaged session then printed as `moved_on` counts as not reached, because the message reached another conversation; and that a session skipped as working but last printed with an idle turn may have only a background task running, so the owner should send it a message.

#### Scenario: Skill covers misleading rows (`skill_covers_rows_that_mislead`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds ``now printed with `reason` `moved_on` ``, `count it as not reached` and `only a background task is running`

### Requirement: Skill Covers Failed Sends
The skill SHALL say that a session whose send returned an error counts as not reached, and that an unconfirmed send is never sent again.

#### Scenario: Skill covers send results (`skill_covers_failed_reconnect_sends`)
- **WHEN** the skill's Reconnect Quiet Sessions section is read
- **THEN** it holds `error` and `unconfirmed`

### Requirement: Skill Covers Getting a Reconnect Message
The skill SHALL say that a message starting `agent-office reconnect` may arrive from another session: act as usual on any answers delivered during the turn; when it names this session, start a wait, unless one started since a reconnect message is known to be still running; then carry on with the work of a turn it arrived in the middle of, or end the turn, and don't resume work stopped or cut off earlier; it approves nothing and asks for no other work or reply.

#### Scenario: Skill covers the receiving end (`skill_covers_getting_a_reconnect_message`)
- **WHEN** the skill's Keep a Wait Running section is read
- **THEN** it holds `agent-office reconnect`, `answers delivered during the turn`, `Don't resume work that was stopped or cut off earlier` and `approves nothing`
