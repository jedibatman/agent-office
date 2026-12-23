## ADDED Requirements

### Requirement: Owner Status Says Since When Nobody Listens
Each owner status in `GET /api/pages`, `GET /api/pages/{id}` and `POST /api/page-previews` SHALL carry `not_listening_since_ms`: null while at least one wait for the session is connected, else the time in milliseconds since when none has been. It SHALL be read after the reply's position. It is the raw time: the service applies no delay to it.

#### Scenario: The three reads agree (`api_owner_reads_carry_not_listening_since`)
- **WHEN** a session that owns a page has no wait, then one connects, then it disconnects, and the page list, the page and its preview are read each time
- **THEN** all three carry the service's start time, then null, then one and the same time no earlier than the disconnect

## MODIFIED Requirements

### Requirement: Page List With Waiting on You
`GET /api/pages` SHALL return `{boot, seq, pages, waiting, sessions}`: M1's snapshot (position and page summaries), the ids from M1's Waiting on You query, and `sessions`, an object keyed by session id holding the owner status (`label`, `turn`, `last_hook_ms`, `run_open`, `open_label`, `not_listening_since_ms`) of every session that owns a listed page, all but `not_listening_since_ms` read in one store call. No session's folder, records folder or host reference SHALL be in the reply.

#### Scenario: List and waiting together (`api_pages_lists_summaries_and_waiting_in_one_read`)
- **WHEN** two question pages exist, one answered by a person and one not, plus a work page
- **THEN** `pages` lists all three and `waiting` holds only the unanswered question page, with one `(boot, seq)` for both

#### Scenario: Owners listed without folders (`api_pages_includes_owner_sessions`)
- **WHEN** sessions A (busy, folder `/u/repos/alpha`) and B (idle) each own a page
- **THEN** `sessions` has exactly A and B, A with `label: "alpha"` and `turn: "busy"`, B with `turn: "idle"`, and the reply contains neither folder

### Requirement: Page Owner Status
`GET /api/pages/{id}` SHALL also return `owner`: the owner status of the page's session as in `GET /api/pages`, read in the same store call as the page except for `not_listening_since_ms`. No folder, records folder, host reference or session link SHALL be in the reply.

#### Scenario: Owner on the page (`api_page_includes_owner`)
- **WHEN** a page whose session is busy, with folder `/u/repos/alpha`, is read
- **THEN** `owner` is `{label: "alpha", turn: "busy", last_hook_ms, run_open: false, open_label: null, not_listening_since_ms}` and the reply doesn't contain the folder

#### Scenario: Label without the reference (`api_owner_status_has_label_and_no_reference`)
- **WHEN** a page's session has the host reference `local_0f1e2d3c`, and the page, the page list and the page's preview are read
- **THEN** each owner status has `open_label: "Open in Claude"`, and no reply contains `local_0f1e2d3c` or `claude://`

### Requirement: Page Previews Route
`POST /api/page-previews` with `{ids}` (1 to 50 valid page ids, no other field; a repeated id is answered once, at its first position) SHALL return `{boot, seq, pages, missing}`, all but `not_listening_since_ms` in each `owner` from one store read: for each listed page in the order asked, its page view plus `closed`, `pinned_ms`, `held`, `claimed`, `owner` and, for a report, `report_html` rendered as `GET /api/pages/{id}` renders it; `missing` SHALL list ids with no page.

#### Scenario: Many in one reply (`api_page_previews_reads_many_in_one_reply`)
- **WHEN** a paired browser asks for three pages, one of them twice, and one unknown id
- **THEN** the reply lists the three once each in order of first appearance with one `boot` and `seq`, and `missing` holds the unknown id

#### Scenario: Reports render as the page read does (`api_page_previews_render_report_like_get_page`)
- **WHEN** a Markdown report is previewed
- **THEN** its `report_html` equals the `report_html` of `GET /api/pages/{id}`
