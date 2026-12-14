## ADDED Requirements

### Requirement: Update Socket Routes
Besides the routes in "Socket Routes", the socket SHALL serve `POST /updates/check` (returns `{version, latest, available, mode, channel, last_error, last_install, plist_outdated}`), `POST /updates/settings` (takes only `{channel}`), `POST /updates/mode` (takes `{mode}`, returns `{mode, confirmed, dialog_open}`) and `POST /updates/install` (takes `{to?}`, returns `{restarting}`), with snake_case fields, behind the same owner checks; see `self-update`.

#### Scenario: Update check over the socket (`update_check_route_answers_over_socket`)
- **WHEN** the test feed names a newer release and a client posts `POST /updates/check` on the socket
- **THEN** it gets `available: true` with the version, the latest release, the mode, the channel, the last error, the last install and `plist_outdated`

#### Scenario: The channel route refuses the mode (`agent_settings_route_refuses_mode`)
- **WHEN** a request on `POST /updates/settings` carries `mode`
- **THEN** it gets 422 `invalid_data` and the mode is unchanged

#### Scenario: Mode route needs the owner for auto (`agent_mode_route_auto_needs_turn_on`)
- **WHEN** a client posts `{mode: "auto"}` to `POST /updates/mode` while the mode is `notify` and the fake dialog answers Turn On
- **THEN** it gets `{mode: "auto", confirmed: true, dialog_open: false}` and one dialog was shown

### Requirement: Install Route Version Check
`POST /updates/install` SHALL refuse a `to` other than a semver version of at most 64 bytes with 422 `invalid_data` at `to`, before it takes the update lock.

#### Scenario: Bad install version (`agent_install_route_refuses_bad_to`)
- **WHEN** `POST /updates/install` carries a `to` that isn't a version, is empty, is longer than 64 bytes, or isn't a string
- **THEN** it gets 422 `invalid_data` at `to`, nothing is fetched, no lock is taken and nothing is recorded

## MODIFIED Requirements

### Requirement: Error Shape
Errors SHALL be JSON `{code, detail}`, where `code` is the error's fixed lowercase code and `detail` never contains page data. A data path in `detail` SHALL be cut to 200 characters. A body nested past the depth limit SHALL get `TooLarge{what:"depth"}` before it is parsed. A body that isn't one JSON object, or has bytes after it, SHALL get 422 `invalid_data` at `body`.

#### Scenario: Stable error codes (`error_codes_are_stable`)
- **WHEN** each error variant (`NotFound`, `Exists`, `TooLarge`, `InvalidData`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `VersionGone`, `LeaseLost`, `BadTransition`, `RunOpen`, `NotOwner`, `Protected`, `AnswersPending`, `SocketPathTooLong`, `AlreadyRunning`, `Io`, `Db`) is mapped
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
Errors SHALL map to HTTP status: `NotFound` 404; `Exists`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `LeaseLost`, `BadTransition`, `VersionGone`, `RunOpen`, `NotOwner`, `Protected` and `AnswersPending` 409; `TooLarge` 413; `InvalidData` 422; all others 500. Authentication failures SHALL be 401. Update errors SHALL map as `self-update`'s Update Error Codes lists.

#### Scenario: Status per error (`error_codes_map_to_http_status`)
- **WHEN** a request fails with each error variant in turn
- **THEN** the reply status matches the mapping

#### Scenario: Update errors (`update_error_codes_map_to_status_and_exit`)
- **WHEN** each update error is mapped
- **THEN** its status matches `self-update`'s list
