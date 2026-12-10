## MODIFIED Requirements

### Requirement: Page List With Waiting on You
`GET /api/pages` SHALL return `{boot, seq, pages, waiting, sessions}`: M1's snapshot (position and page summaries), the ids from M1's Waiting on You query, and `sessions`, an object keyed by session id holding the owner status (`label`, `turn`, `last_hook_ms`, `run_open`) of every session that owns a listed page, all read in one store call. No session's folder or records folder SHALL be in the reply.

#### Scenario: List and waiting together (`api_pages_lists_summaries_and_waiting_in_one_read`)
- **WHEN** two question pages exist, one answered by a person and one not, plus a work page
- **THEN** `pages` lists all three and `waiting` holds only the unanswered question page, with one `(boot, seq)` for both

#### Scenario: Owners listed without folders (`api_pages_includes_owner_sessions`)
- **WHEN** sessions A (busy, folder `/u/repos/alpha`) and B (idle) each own a page
- **THEN** `sessions` has exactly A and B, A with `label: "alpha"` and `turn: "busy"`, B with `turn: "idle"`, and the reply contains neither folder

### Requirement: Page Owner Status
`GET /api/pages/{id}` SHALL also return `owner`: the owner status of the page's session as in `GET /api/pages`, read in the same store call as the page. No folder or records folder SHALL be in the reply.

#### Scenario: Owner on the page (`api_page_includes_owner`)
- **WHEN** a page whose session is busy, with folder `/u/repos/alpha`, is read
- **THEN** `owner` is `{label: "alpha", turn: "busy", last_hook_ms, run_open: false}` and the reply doesn't contain the folder

### Requirement: Page Previews Are Private and Read-Only
The page previews reply SHALL carry no answers, claim tokens, client ids, folders or records folders. The route SHALL change nothing and send no event, and SHALL log the route and the number of ids only.

#### Scenario: Nothing private (`api_page_previews_has_no_answers_tokens_or_folders`)
- **WHEN** a page with held and claimed answers, owned by a session with a folder, is previewed
- **THEN** the reply has its counts and owner label but no `answers`, `token`, `claim_token`, `client_id`, folder or records folder

#### Scenario: Count only in the log (`api_page_previews_logs_count_only`)
- **WHEN** two pages titled with unique markers are previewed
- **THEN** the route logs only at DEBUG (the route and `ids=2`), so the service's INFO log has no line for it, and the log holds neither marker, either id, nor the token

#### Scenario: Read-only (`api_page_previews_changes_nothing`)
- **WHEN** previews are read while an event stream is open
- **THEN** no event arrives and `GET /api/pages` is unchanged
