## ADDED Requirements

### Requirement: Refusals About Unclear Buttons Say What to Do
`UnclearChoice` SHALL map to the code `unclear_choice` and HTTP 422. Its `detail` SHALL be the code, the path and one fixed sentence, one for asks and one for drafts, that is enough for an agent whose skill doesn't know the fields: for asks, both kinds of card, when each is used, their fields, and what `confirmOnly` is for; for drafts, `recommend`, its two values and its `why`. It SHALL hold no page data.

#### Scenario: Refused publishes (`publish_refusals_about_unclear_buttons_say_what_to_do`)
- **WHEN** `agent-office publish` sends an ask as agents wrote it before the change, then two drafts without `recommend`
- **THEN** each exits 3 with `unclear_choice` and the path; the first names `ifRejected`, `effect`, `why`, `confirmOnly`, `never to skip writing effects`, `only for a change you recommend`, every refused name and where background goes, the second `recommend`, `approve` and `skip`, and neither holds the page's text

#### Scenario: The refusal is enough (`cards_written_from_the_refusal_publish`)
- **WHEN** the refused ask is written again as each kind of card the refusal describes, and as a fact to confirm
- **THEN** all three publish

## MODIFIED Requirements

### Requirement: Error Shape
Errors SHALL be JSON `{code, detail}`, where `code` is the error's fixed lowercase code and `detail` never contains page data. A data path in `detail` SHALL be cut to 200 characters. A body nested past the depth limit SHALL get `TooLarge{what:"depth"}` before it is parsed. A body that isn't one JSON object, or has bytes after it, SHALL get 422 `invalid_data` at `body`.

#### Scenario: Stable error codes (`error_codes_are_stable`)
- **WHEN** each error variant (`NotFound`, `Exists`, `TooLarge`, `InvalidData`, `MissingWhy`, `StrayWhy`, `UnclearChoice`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `VersionGone`, `LeaseLost`, `BadTransition`, `RunOpen`, `NotOwner`, `Protected`, `AnswersPending`, `PageRewriting`, `SocketPathTooLong`, `AlreadyRunning`, `Io`, `Db`) is mapped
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
Errors SHALL map to HTTP status: `NotFound` 404; `Exists`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `LeaseLost`, `BadTransition`, `VersionGone`, `RunOpen`, `NotOwner`, `Protected`, `AnswersPending` and `PageRewriting` 409; `TooLarge` 413; `InvalidData`, `MissingWhy`, `StrayWhy` and `UnclearChoice` 422; all others 500. Authentication failures SHALL be 401. Update errors SHALL map as `self-update`'s Update Error Codes lists.

#### Scenario: Status per error (`error_codes_map_to_http_status`)
- **WHEN** a request fails with each error variant in turn
- **THEN** the reply status matches the mapping

#### Scenario: Update errors (`update_error_codes_map_to_status_and_exit`)
- **WHEN** each update error is mapped
- **THEN** its status matches `self-update`'s list
