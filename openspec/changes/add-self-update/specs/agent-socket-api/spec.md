## ADDED Requirements

### Requirement: Update Socket Routes
Besides the routes in "Socket Routes", the socket SHALL serve `POST /updates/check` (returns `{version, latest, available}`), `POST /updates/settings` (takes only `{channel}`) and `POST /updates/install` (takes `{to?}`, returns `{restarting}`), with snake_case fields, behind the same owner checks; see `self-update`.

#### Scenario: Update check over the socket (`update_check_route_answers_over_socket`)
- **WHEN** the fake `gh` serves a newer release and a client posts `POST /updates/check` on the socket
- **THEN** it gets `{version, latest, available: true}`

#### Scenario: Agents can't set the mode (`agent_settings_route_refuses_mode`)
- **WHEN** a request on `POST /updates/settings` carries `mode`
- **THEN** it gets 422 `invalid_data` and the mode is unchanged

## MODIFIED Requirements

### Requirement: Error to HTTP Status
Errors SHALL map to HTTP status: `NotFound` 404; `Exists`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `LeaseLost`, `BadTransition`, `VersionGone`, `RunOpen`, `NotOwner`, `Protected` and `AnswersPending` 409; `TooLarge` 413; `InvalidData` 422; all others 500. Authentication failures SHALL be 401. Update errors SHALL map as `self-update`'s Update Error Codes lists.

#### Scenario: Status per error (`error_codes_map_to_http_status`)
- **WHEN** a request fails with each error variant in turn
- **THEN** the reply status matches the mapping

#### Scenario: Update errors (`update_error_codes_map_to_status_and_exit`)
- **WHEN** each update error is mapped
- **THEN** its status matches `self-update`'s list
