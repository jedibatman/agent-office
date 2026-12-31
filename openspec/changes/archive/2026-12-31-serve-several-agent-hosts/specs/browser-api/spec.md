## ADDED Requirements

### Requirement: A Session Opens in Its Own Host
The open session route SHALL ask the binding of the page session's own host for the link. When that host isn't built in, the reply SHALL be 409 `no_session_link`. No browser reply SHALL hold a session's host id.

#### Scenario: Unknown host (`api_open_session_unknown_host_is_409`)
- **WHEN** the database holds the host `gone` and the reference `local_0f1e2d3c` for a page's session, and the open session route is posted for it
- **THEN** the reply is 409 `no_session_link`, the opener never runs, and the page's `owner` has a null `open_label` and no reply names `gone`
