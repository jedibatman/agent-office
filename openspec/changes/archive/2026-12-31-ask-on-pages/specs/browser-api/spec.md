## ADDED Requirements

### Requirement: Question Setting Route
Loopback TCP SHALL serve `POST /api/settings/ask-on-pages` with `{on: bool}`, returning `{on}`, behind the `browser-access` checks and with no dialog; unknown body fields SHALL get 422. `GET /api/settings` SHALL also return `ask_on_pages: {on}`.

#### Scenario: On and off (`ask_on_pages_route_turns_on_and_off`)
- **WHEN** a paired browser posts `{on: true}` and then `{on: false}`
- **THEN** `GET /api/settings` reads on, then off, and no dialog is run

#### Scenario: Behind the checks (`ask_on_pages_route_needs_cookie_and_header`)
- **WHEN** it is posted to without the cookie, or without `X-Agent-Office`
- **THEN** it is refused as other browser routes are and the setting is unchanged
