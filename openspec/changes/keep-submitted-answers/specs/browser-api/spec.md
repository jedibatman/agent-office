## ADDED Requirements

### Requirement: Earlier Version Route
`GET /api/pages/{id}/versions/{v}` SHALL return `{version, data}` for a version of the page the store still keeps, behind the `browser-access` checks. A page that doesn't exist SHALL get 404 `not_found`; a version pruned or never published SHALL get 409 `version_gone`, and a `v` that isn't a whole number from 1 up SHALL get 422 `invalid_data`. It SHALL change nothing and log only the route, page id and error code.

#### Scenario: Earlier version read (`api_earlier_version_returns_its_data`)
- **WHEN** a page has versions 1 and 2 and the browser asks for version 1
- **THEN** it gets version 1's data and nothing about the page changes

#### Scenario: Pruned or missing version (`api_pruned_version_is_version_gone`)
- **WHEN** the browser asks for a pruned version, a version not yet published, version `0`, version `x`, a page that doesn't exist, and a version without a cookie
- **THEN** the first two get 409 `version_gone`, the next two 422 `invalid_data`, then 404 `not_found` and 401 `unauthorized`

## MODIFIED Requirements

### Requirement: Browser Routes
Loopback TCP SHALL serve these JSON routes with snake_case fields, each behind the checks in `browser-access`: `POST /api/pair`, `GET /api/pages`, `GET /api/pages/{id}`, `GET /api/pages/{id}/versions/{v}`, `POST /api/pages/{id}/answers`, `DELETE /api/pages/{id}` and `GET /api/events`. An unknown `/api` route or method SHALL get 404 `not_found` after the checks. Request bodies over 64 KiB SHALL get 413 `too_large`. Errors SHALL use M1's `{code, detail}` shape and its error-to-status table.

#### Scenario: Unknown API route (`unknown_api_route_is_404_after_auth`)
- **WHEN** a request with a valid cookie asks for `GET /api/nope` and `DELETE /api/pages` (no id), and another without a cookie asks for `GET /api/nope`
- **THEN** the first two get 404 `not_found` and the last 401 `unauthorized`

#### Scenario: Big body (`api_body_over_64_kib_is_413`)
- **WHEN** a submit body is larger than 64 KiB
- **THEN** it gets 413 `too_large` and nothing is stored
