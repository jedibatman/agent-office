## ADDED Requirements

### Requirement: A Submit on a Page Being Rewritten
`POST /api/pages/{id}/answers` SHALL answer a `PageRewriting` refusal with 409 `page_rewriting`.

#### Scenario: Refused (`api_submit_while_rewriting_is_409_page_rewriting`)
- **WHEN** a paired browser submits an answer to a page whose state has `rewriting: true`
- **THEN** it gets 409 `page_rewriting` and nothing is stored

## MODIFIED Requirements

### Requirement: Page Previews Route
`POST /api/page-previews` with `{ids}` (1 to 50 valid page ids, no other field; a repeated id is answered once, at its first position) SHALL return `{boot, seq, pages, missing}`, all but `not_listening_since_ms` in each `owner` from one store read: for each listed page in the order asked, its page view plus `closed`, `rewriting`, `pinned_ms`, `held`, `claimed`, `owner` and, for a report, `report_html` rendered as `GET /api/pages/{id}` renders it; `missing` SHALL list ids with no page.

#### Scenario: Many in one reply (`api_page_previews_reads_many_in_one_reply`)
- **WHEN** a paired browser asks for three pages, one of them twice, and one unknown id
- **THEN** the reply lists the three once each in order of first appearance with one `boot` and `seq`, and `missing` holds the unknown id

#### Scenario: Reports render as the page read does (`api_page_previews_render_report_like_get_page`)
- **WHEN** a Markdown report is previewed
- **THEN** its `report_html` equals the `report_html` of `GET /api/pages/{id}`
