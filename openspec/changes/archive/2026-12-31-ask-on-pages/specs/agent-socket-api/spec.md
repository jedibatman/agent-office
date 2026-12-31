## ADDED Requirements

### Requirement: Settings Route
The socket SHALL serve `GET /settings`, returning `{ask_on_pages: {on}}`, with the same authentication and error shape as the other routes. It SHALL serve no route that changes the setting.

#### Scenario: Read only (`settings_route_is_read_only_over_socket`)
- **WHEN** a client reads `GET /settings`, then posts to `/settings` and `/settings/ask-on-pages`
- **THEN** the first gets the setting, the others are refused, and the setting is unchanged
