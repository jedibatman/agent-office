## ADDED Requirements

### Requirement: Show Route
The socket SHALL serve `GET /pages/{id}/show`, answering `{page, session, last_submit, entries}` read in one store call, for any caller that passes the socket's checks. `session` SHALL hold the owning session's `id`, `folder` and `host`; `entries` the page's answers without client ids, and its replies. It SHALL be read-only and send no event. An undecodable page id gets 422 `invalid_data` naming `id`, an unknown page 404 `not_found`. It SHALL log the route, page id and entry count only.

#### Scenario: Read over the socket (`show_over_socket`)
- **WHEN** a client reads a page with two answers and a reply, then an unknown page, then `GET /pages/%FF/show`
- **THEN** the first gets the page, its session and three entries in time order with no client id, the others 404 and 422, and no event is sent

#### Scenario: Not in the log (`show_logs_no_content`)
- **WHEN** a page with known words in its title, data, folder and answers is read
- **THEN** the log holds the page id and none of the words

#### Scenario: Not for the browser (`show_route_is_socket_only`)
- **WHEN** `GET /pages/{id}/show` is requested on loopback TCP
- **THEN** it doesn't return the page
