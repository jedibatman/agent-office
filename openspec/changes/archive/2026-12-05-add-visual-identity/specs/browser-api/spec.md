## ADDED Requirements

### Requirement: Page Previews Route
`POST /api/page-previews` with `{ids}` (1 to 50 valid page ids, no other field; a repeated id is answered once, at its first position) SHALL return `{boot, seq, pages, missing}` from one store read: for each listed page in the order asked, its page view plus `closed`, `pinned_ms`, `held`, `claimed`, `owner` and, for a report, `report_html` rendered as `GET /api/pages/{id}` renders it; `missing` SHALL list ids with no page.

#### Scenario: Many in one reply (`api_page_previews_reads_many_in_one_reply`)
- **WHEN** a paired browser asks for three pages, one of them twice, and one unknown id
- **THEN** the reply lists the three once each in order of first appearance with one `boot` and `seq`, and `missing` holds the unknown id

#### Scenario: Reports render as the page read does (`api_page_previews_render_report_like_get_page`)
- **WHEN** a Markdown report is previewed
- **THEN** its `report_html` equals the `report_html` of `GET /api/pages/{id}`

### Requirement: Page Previews Request Checks
The page previews route SHALL refuse a bad body (no ids, more than 50, an invalid id, any other field) with 422 `invalid_data`, and SHALL pass the same Host, Origin, header and cookie checks as every `/api` route.

#### Scenario: Bad bodies (`api_page_previews_refuses_bad_bodies`)
- **WHEN** previews are asked with no ids, 51 ids, an invalid id, and an extra field
- **THEN** each gets 422 `invalid_data`

#### Scenario: Guards apply (`api_page_previews_needs_cookie_header_and_origin`)
- **WHEN** it is sent without a cookie, without `X-Agent-Office: 1`, or with a foreign `Origin`
- **THEN** it gets 401, 403 and 403

### Requirement: Page Previews Are Private and Read-Only
The page previews reply SHALL carry no answers, claim tokens, client ids, folders or config dirs. The route SHALL change nothing and send no event, and SHALL log the route and the number of ids only.

#### Scenario: Nothing private (`api_page_previews_has_no_answers_tokens_or_folders`)
- **WHEN** a page with held and claimed answers, owned by a session with a folder, is previewed
- **THEN** the reply has its counts and owner label but no `answers`, `token`, `claim_token`, `client_id`, folder or config dir

#### Scenario: Count only in the log (`api_page_previews_logs_count_only`)
- **WHEN** two pages titled with unique markers are previewed
- **THEN** the route logs only at DEBUG (the route and `ids=2`), so the service's INFO log has no line for it, and the log holds neither marker, either id, nor the token

#### Scenario: Read-only (`api_page_previews_changes_nothing`)
- **WHEN** previews are read while an event stream is open
- **THEN** no event arrives and `GET /api/pages` is unchanged
