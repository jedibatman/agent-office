# Spec Delta: Browser API

## MODIFIED Requirements

### Requirement: Browser Events Stream
`GET /api/events` SHALL stream M1's envelopes as server-sent events exactly as the socket's `/events` does: `seq` as the event id except on `Resync`, `Resync` on lag, and a keep-alive comment every 15 s.

#### Scenario: Events reach the browser (`api_events_stream_delivers_page_changed`)
- **WHEN** a client with a valid cookie is subscribed to `GET /api/events` and an agent publishes
- **THEN** it receives a `page_changed` envelope

#### Scenario: Events need the cookie (`api_events_without_cookie_is_401`)
- **WHEN** `GET /api/events` is opened without a cookie
- **THEN** it gets 401 and no stream
