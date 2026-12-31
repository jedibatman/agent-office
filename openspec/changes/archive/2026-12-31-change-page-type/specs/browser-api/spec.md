# browser-api Delta

## MODIFIED Requirements

### Requirement: Earlier Version Route
`GET /api/pages/{id}/versions/{v}` SHALL return `{version, page_type, data}`, with the type that version was published as, for a version of the page the store still keeps, behind the `browser-access` checks. A page that doesn't exist SHALL get 404 `not_found`; a version pruned or never published SHALL get 409 `version_gone`, and a `v` that isn't a whole number from 1 up SHALL get 422 `invalid_data`. It SHALL change nothing and log only the route, page id and error code.

#### Scenario: Earlier version read (`api_earlier_version_returns_its_data`)
- **WHEN** a page has versions 1 and 2 and the browser asks for version 1
- **THEN** it gets version 1's data and nothing about the page changes

#### Scenario: Pruned or missing version (`api_pruned_version_is_version_gone`)
- **WHEN** the browser asks for a pruned version, a version not yet published, version `0`, version `x`, a page that doesn't exist, and a version without a cookie
- **THEN** the first two get 409 `version_gone`, the next two 422 `invalid_data`, then 404 `not_found` and 401 `unauthorized`

#### Scenario: Earlier type (`api_earlier_version_returns_its_type`)
- **WHEN** an options page has become a plan and the browser asks for version 1
- **THEN** it gets `page_type` `options` with version 1's data

## ADDED Requirements

### Requirement: Answers Carry the Type They Were Made On
Each answer in a page read SHALL carry the `page_type` of the version it was made on. The answers that `take`, the hook lines and the socket API give SHALL keep their shape.

#### Scenario: Answers from before a change (`api_page_answers_carry_the_type_they_were_made_on`)
- **WHEN** an options page with an answer has become a plan with an answer
- **THEN** the page reads as a plan, and its answers carry `options` and `plan`
