# agent-socket-api Delta

## MODIFIED Requirements

### Requirement: Error to HTTP Status
Errors SHALL map to HTTP status: `NotFound` 404; `Exists`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `LeaseLost`, `BadTransition`, `VersionGone`, `RunOpen`, `NotOwner`, `Protected`, `AnswersPending`, `PageRewriting` and `TypeChangeRefused` 409; `TooLarge` 413; `InvalidData`, `MissingWhy` and `StrayWhy` 422; all others 500. Authentication failures SHALL be 401. Update errors SHALL map as `self-update`'s Update Error Codes lists.

#### Scenario: Status per error (`error_codes_map_to_http_status`)
- **WHEN** a request fails with each error variant in turn
- **THEN** the reply status matches the mapping

#### Scenario: Update errors (`update_error_codes_map_to_status_and_exit`)
- **WHEN** each update error is mapped
- **THEN** its status matches `self-update`'s list

## ADDED Requirements

### Requirement: A Refused Type Change Says What to Do
`TypeChangeRefused` SHALL map to the code `type_change_refused` and HTTP 409. Its `detail` SHALL be the code and one fixed sentence that names the page's type and what to do: for checks and work, to use a new id; for another session's page, to use another id, or to publish it in its own type first to take it over. It SHALL hold no page data.

#### Scenario: Refused publishes (`type_change_refusals_say_what_to_do`)
- **WHEN** `agent-office publish` sends a work page as options, and another session's options page as a plan
- **THEN** each exits 3 with `type_change_refused`; the first names `work` and says `new id`, the second names `options` and says `publish it as` and `another id`, and neither holds the page's title or text
