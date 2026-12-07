## ADDED Requirements

### Requirement: Client Ids Only in the Page Read
Answers' client ids SHALL reach only the paired browser, through `GET /api/pages/{id}`. The `take` and hook lines, the socket API and the page previews SHALL NOT carry them.

#### Scenario: Agents get no client id (`answer_then_take_prints_and_acks`, `post_tool_use_delivers_held_as_context`)
- **WHEN** an answer is taken with `take` or handed over by a hook
- **THEN** its line holds exactly `id`, `page`, `version`, `kind`, `data`, `anchor`, `made_ms` and `by_person`

## MODIFIED Requirements

### Requirement: Page With Its Answers
`GET /api/pages/{id}` SHALL return M1's page view (with `boot` and `seq`) plus `answers`: every answer of the page as M1's answer view with its `client_id`, never with a claim token. For a report whose `format` is `markdown`, the reply SHALL also carry `report_html`, the body rendered by pulldown-cmark with tables and strikethrough on and task lists off; for `format: html` it SHALL carry the body unchanged as `report_html`. The service SHALL NOT sanitise; the UI does.

#### Scenario: Answers listed without secrets (`api_page_includes_answers_without_tokens`)
- **WHEN** a page has a held, a claimed and a taken answer, sent with client ids `c1`, `c2` and `c3`
- **THEN** the reply lists all three with their statuses and client ids `c1`, `c2` and `c3`, and no `token` or `claim_token`

#### Scenario: Markdown report rendered (`api_page_renders_markdown_report`)
- **WHEN** a report page with `format: markdown` and a table in its body is read
- **THEN** `report_html` holds the rendered `<table>`
