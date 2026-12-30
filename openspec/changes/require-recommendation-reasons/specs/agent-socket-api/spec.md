## ADDED Requirements

### Requirement: A Missing Reason Is Explained
`MissingWhy` SHALL map to the code `missing_why` and HTTP 422. Its `detail` SHALL be `missing_why: `, the path, and one fixed sentence saying that every recommended option needs a `why`, what it holds, and not to drop `recommended` instead, so an agent whose skill doesn't know the field can fix the page. It SHALL hold no page data.

#### Scenario: Refused publish (`publish_without_a_why_says_what_to_write`)
- **WHEN** `agent-office publish` sends an options page whose recommended option has no `why`
- **THEN** it exits 3 and stderr holds `missing_why`, `questions[0].options[0].why`, `beats the other options`, `would change your pick` and `don't drop`, and none of the page's text

## MODIFIED Requirements

### Requirement: Error Shape
Errors SHALL be JSON `{code, detail}`, where `code` is the error's fixed lowercase code and `detail` never contains page data. A data path in `detail` SHALL be cut to 200 characters. A body nested past the depth limit SHALL get `TooLarge{what:"depth"}` before it is parsed. A body that isn't one JSON object, or has bytes after it, SHALL get 422 `invalid_data` at `body`.

#### Scenario: Stable error codes (`error_codes_are_stable`)
- **WHEN** each error variant (`NotFound`, `Exists`, `TooLarge`, `InvalidData`, `MissingWhy`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `VersionGone`, `LeaseLost`, `BadTransition`, `RunOpen`, `NotOwner`, `Protected`, `AnswersPending`, `PageRewriting`, `SocketPathTooLong`, `AlreadyRunning`, `Io`, `Db`) is mapped
- **THEN** each maps to a fixed lowercase code string

#### Scenario: Deep body (`deep_json_is_too_large_over_socket`)
- **WHEN** a request body is nested 200 levels deep, past the parser's own limit
- **THEN** it gets 413 `too_large` with detail `too_large: depth`, while data at exactly 32 levels still passes the depth check

#### Scenario: Undecodable page id (`undecodable_page_id_is_json_invalid_data`)
- **WHEN** `GET /pages/%FF`, `DELETE /pages/%FF` or `PATCH /pages/%FF/state` is requested
- **THEN** it gets 422 with `{"code": "invalid_data", "detail": "invalid_data: id"}`

#### Scenario: Long path in detail (`long_path_in_detail_is_capped`)
- **WHEN** a refusal names a data path longer than 200 characters
- **THEN** `detail` shows only its first 200 characters

#### Scenario: Unknown page (`unknown_page_is_404_not_found`)
- **WHEN** a client reads a page id that does not exist
- **THEN** it gets 404 with `{code, detail}` carrying the `NotFound` code

#### Scenario: One object only (`trailing_bytes_after_body_are_invalid_data`, `agent_mode_route_rejects_bad_body`)
- **WHEN** `PATCH /pages/{id}/state` gets `{}x`, `{} {}` or `[]`, and `POST /updates/mode` gets a JSON string, an array, or an object followed by more bytes
- **THEN** each gets 422 `{"code": "invalid_data", "detail": "invalid_data: body"}`

### Requirement: Error to HTTP Status
Errors SHALL map to HTTP status: `NotFound` 404; `Exists`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `LeaseLost`, `BadTransition`, `VersionGone`, `RunOpen`, `NotOwner`, `Protected`, `AnswersPending` and `PageRewriting` 409; `TooLarge` 413; `InvalidData` and `MissingWhy` 422; all others 500. Authentication failures SHALL be 401. Update errors SHALL map as `self-update`'s Update Error Codes lists.

#### Scenario: Status per error (`error_codes_map_to_http_status`)
- **WHEN** a request fails with each error variant in turn
- **THEN** the reply status matches the mapping

#### Scenario: Update errors (`update_error_codes_map_to_status_and_exit`)
- **WHEN** each update error is mapped
- **THEN** its status matches `self-update`'s list
