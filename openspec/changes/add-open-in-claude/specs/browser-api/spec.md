## ADDED Requirements

### Requirement: Open Session Route
`POST /api/pages/{id}/open-session` with the body `{}` SHALL open the link the agent-host binding makes for the page's session, through the platform's opener, and reply `{"opened": true}` once the opener accepts it. It SHALL take no address or reference from the request, change no stored data and send no event.

#### Scenario: Opened (`api_open_session_launches_the_owners_link`)
- **WHEN** a paired browser posts `{}` for a page whose session has the host reference `local_0f1e2d3c`
- **THEN** the opener is given `claude://claude.ai/epitaxy/local_0f1e2d3c` once, on its stdin and not in its arguments, and the reply is `{"opened": true}`

### Requirement: Open Session Refusals
The open session route SHALL answer 404 `not_found` for a page that doesn't exist, 409 `no_session_link` when the binding gives no link for the page's session, and 500 `open_failed` when the opener fails or runs over its time. It SHALL be behind the checks in `browser-access`, and SHALL log the route, page id and code only.

#### Scenario: Nothing to open (`api_open_session_without_link_is_409`)
- **WHEN** it is posted for a page whose session has no host reference, for a missing page, and with a body naming a `url`
- **THEN** the replies are 409 `no_session_link`, 404 `not_found` and 422 `invalid_data`, and the opener never runs

#### Scenario: A stored reference in another form (`api_open_session_never_launches_a_malformed_reference`)
- **WHEN** the database holds the reference `x" & quit & "` for the page's session, written directly
- **THEN** the reply is 409 `no_session_link` and the opener never runs

#### Scenario: Opener fails (`api_open_session_reports_a_failed_launch`)
- **WHEN** the opener exits non-zero, and in another run doesn't finish within its time
- **THEN** both replies are 500 `open_failed`, and the second opener has been killed

#### Scenario: Same checks (`api_open_session_needs_paired_session_and_origin`)
- **WHEN** it is posted without the cookie, without `X-Agent-Office`, and without an `Origin`
- **THEN** the first gets 401 `unauthorized` and the others 403 `forbidden`, and the opener never runs

#### Scenario: Log (`api_open_session_logs_page_id_only`)
- **WHEN** one open succeeds and one fails
- **THEN** the log names the route and page id for each and the code for the failure, and contains neither the reference nor the link

### Requirement: Tests Never Open a Real App
In a debug build with test hooks on and no test opener set, opening a session or a page SHALL fail without starting a program. The web test harness SHALL give every service it starts a stand-in opener.

#### Scenario: No stand-in (`test_hooks_without_opener_start_nothing`)
- **WHEN** the launcher runs with test hooks on and `AGENT_OFFICE_TEST_OPENER` unset
- **THEN** it returns an error and no program is started

## MODIFIED Requirements

### Requirement: Page List With Waiting on You
`GET /api/pages` SHALL return `{boot, seq, pages, waiting, sessions}`: M1's snapshot (position and page summaries), the ids from M1's Waiting on You query, and `sessions`, an object keyed by session id holding the owner status (`label`, `turn`, `last_hook_ms`, `run_open`, `open_label`) of every session that owns a listed page, all read in one store call. No session's folder, records folder or host reference SHALL be in the reply.

#### Scenario: List and waiting together (`api_pages_lists_summaries_and_waiting_in_one_read`)
- **WHEN** two question pages exist, one answered by a person and one not, plus a work page
- **THEN** `pages` lists all three and `waiting` holds only the unanswered question page, with one `(boot, seq)` for both

#### Scenario: Owners listed without folders (`api_pages_includes_owner_sessions`)
- **WHEN** sessions A (busy, folder `/u/repos/alpha`) and B (idle) each own a page
- **THEN** `sessions` has exactly A and B, A with `label: "alpha"` and `turn: "busy"`, B with `turn: "idle"`, and the reply contains neither folder

### Requirement: Page Owner Status
`GET /api/pages/{id}` SHALL also return `owner`: the owner status of the page's session as in `GET /api/pages`, read in the same store call as the page. No folder, records folder, host reference or session link SHALL be in the reply.

#### Scenario: Owner on the page (`api_page_includes_owner`)
- **WHEN** a page whose session is busy, with folder `/u/repos/alpha`, is read
- **THEN** `owner` is `{label: "alpha", turn: "busy", last_hook_ms, run_open: false, open_label: null}` and the reply doesn't contain the folder

#### Scenario: Label without the reference (`api_owner_status_has_label_and_no_reference`)
- **WHEN** a page's session has the host reference `local_0f1e2d3c`, and the page, the page list and the page's preview are read
- **THEN** each owner status has `open_label: "Open in Claude"`, and no reply contains `local_0f1e2d3c` or `claude://`
