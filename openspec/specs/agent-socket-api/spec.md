# agent-socket-api Specification

## Purpose

The owner-only Unix socket that agents, hooks and the CLI use to publish and delete pages, patch state, submit and take answers, and follow change events, plus the loopback health route.

## Requirements

### Requirement: Same-User Peer Check
Every socket request SHALL come from a peer with the same user id as the service, or it SHALL get 401. A peer whose user id can't be read SHALL get 401 too, whatever token it carries.

#### Scenario: Different user (code-review check; no automated test)
- **WHEN** a process running as another user connects to the socket
- **THEN** the request gets 401

#### Scenario: Unreadable user (`unreadable_peer_is_refused`, `unconnected_peer_is_refused`)
- **WHEN** the system can't say which user is on the other end of a connection, and the request carries the current token
- **THEN** the request is refused

### Requirement: Per-Start Socket Token
Every socket request SHALL carry the `X-Agent-Office-Token` header matching `<home>/socket-token`, compared in constant time, or get 401. The token SHALL be new on every start, written to a temp file and renamed, mode 0600. Nothing secret SHALL appear on a command line.

#### Scenario: No token (`request_without_token_is_401`)
- **WHEN** a request has no `X-Agent-Office-Token` header
- **THEN** it gets 401

#### Scenario: Wrong token (`wrong_token_is_401`)
- **WHEN** a request carries a token that does not match the current socket token
- **THEN** it gets 401

#### Scenario: Token changes on restart (`token_changes_on_restart`)
- **WHEN** the service restarts
- **THEN** `<home>/socket-token` holds a new token and the old one gets 401

### Requirement: Owner-Only Socket and Home
The socket file SHALL be mode 0600, inside the home directory, which SHALL be mode 0700.

#### Scenario: Permissions (`socket_and_home_permissions_are_owner_only`)
- **WHEN** the service has started
- **THEN** the socket is mode 0600, the home is mode 0700, and `socket-token` and `service.json` are mode 0600

### Requirement: Socket Routes
The socket SHALL serve JSON routes with snake_case fields: `POST /pages`, `GET /pages`, `GET /pages/{id}`, `DELETE /pages/{id}`, `PATCH /pages/{id}/state?if_revision=`, `POST /answers`, `POST /answers/claim`, `/renew`, `/ack`, `/release`, `GET /answers/held?session=`, `POST /pair-codes` (returns `{code, expires_ms}`, see `browser-access`), `POST /assets` (raw image bytes in, JSON out; see Asset Upload Route), `GET /events` (SSE of envelopes) and `GET /ping`.

#### Scenario: Publish then read (`publish_then_get_over_socket`)
- **WHEN** an agent posts a page to `POST /pages` and then reads `GET /pages/{id}`
- **THEN** it gets back the page at version 1

#### Scenario: List pages (`get_pages_lists_summaries_over_socket`)
- **WHEN** two pages are published and a client reads `GET /pages`
- **THEN** it gets both page summaries

#### Scenario: Held answers route (`held_route_returns_count_and_pages`)
- **WHEN** a session has Held answers on two pages and a client reads `GET /answers/held?session=`
- **THEN** it gets `{count, pages: [id], rewriting: [id]}` with the held count and both page ids

#### Scenario: Bad session or folder (`bad_session_or_folder_is_refused_over_socket`)
- **WHEN** `POST /pages`, `POST /answers/claim` or `GET /answers/held` carries a session id outside `[A-Za-z0-9_-]{1,128}` (or starting with `-`), or a publish carries a relative `folder` or `records_dir`
- **THEN** the request gets 422 `invalid_data` naming `session`, `folder` or `records_dir`, and nothing is written

#### Scenario: Claim, renew and ack (`claim_renew_ack_over_socket`)
- **WHEN** a client claims with `{session, max}`, renews and then acks with the returned tokens
- **THEN** the answers are Taken and the replies are `{done: [ids], lost: [{id, code}]}`

#### Scenario: Pair code over the socket only (`pair_codes_route_is_socket_only`)
- **WHEN** `POST /pair-codes` is called on the socket with the token, and `POST /pair-codes` is called on loopback TCP
- **THEN** the socket returns `{code, expires_ms}` and TCP gets 404 `not_found`

### Requirement: Socket Submits Are Never Person-Made
`POST /answers` on the socket SHALL always store the answer as not person-made, whatever the request says.

#### Scenario: Caller claims to be a person (`socket_submit_is_never_person_made`)
- **WHEN** a socket submit sets `made_by_person` to true
- **THEN** the stored answer is not person-made

### Requirement: Events Stream
`GET /events` SHALL stream envelopes as server-sent events and SHALL send `Resync` to a subscriber that lags.

#### Scenario: Page change arrives on the stream (`events_stream_delivers_page_changed`)
- **WHEN** a client is subscribed to `GET /events` and a page is published
- **THEN** it receives a `PageChanged` envelope

### Requirement: Error Shape
Errors SHALL be JSON `{code, detail}`, where `code` is the error's fixed lowercase code and `detail` never contains page data. A data path in `detail` SHALL be cut to 200 characters. A body nested past the depth limit SHALL get `TooLarge{what:"depth"}` before it is parsed. A body that isn't one JSON object, or has bytes after it, SHALL get 422 `invalid_data` at `body`.

#### Scenario: Stable error codes (`error_codes_are_stable`)
- **WHEN** each error variant (`NotFound`, `Exists`, `TooLarge`, `InvalidData`, `MissingWhy`, `StrayWhy`, `UnclearChoice`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `VersionGone`, `LeaseLost`, `BadTransition`, `RunOpen`, `NotOwner`, `Protected`, `AnswersPending`, `PageRewriting`, `TypeChangeRefused`, `SocketPathTooLong`, `AlreadyRunning`, `Io`, `Db`) is mapped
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
Errors SHALL map to HTTP status: `NotFound` 404; `Exists`, `StaleVersion`, `RevisionMismatch`, `ClientIdReused`, `LeaseLost`, `BadTransition`, `VersionGone`, `RunOpen`, `NotOwner`, `Protected`, `AnswersPending`, `PageRewriting` and `TypeChangeRefused` 409; `TooLarge` 413; `InvalidData`, `MissingWhy`, `StrayWhy` and `UnclearChoice` 422; all others 500. Authentication failures SHALL be 401. Update errors SHALL map as `self-update`'s Update Error Codes lists.

#### Scenario: Status per error (`error_codes_map_to_http_status`)
- **WHEN** a request fails with each error variant in turn
- **THEN** the reply status matches the mapping

#### Scenario: Update errors (`update_error_codes_map_to_status_and_exit`)
- **WHEN** each update error is mapped
- **THEN** its status matches `self-update`'s list

### Requirement: Logs Hold Ids and Codes Only
Logs SHALL contain ids and error codes only, never titles, data, or parser error text that can echo values.

#### Scenario: Failing publish (`failing_publish_logs_no_content`)
- **WHEN** a publish fails validation
- **THEN** the log names the page id and error code and contains none of the title or data

#### Scenario: Sweep and prune counts (`sweep_and_prune_log_their_counts`)
- **WHEN** the lease sweep returns answers to Held, or the prune removes finished answers
- **THEN** the log gets `expired=n` or `pruned=n` at INFO, with no answer or page ids

### Requirement: Loopback Health Route
TCP SHALL listen on `127.0.0.1` only and serve `GET /healthz`, the browser routes under `/api/` (`browser-api`) and the app shell (`browser-access`), all behind the Host check. `/healthz` and `/ping` SHALL be answered without the store thread. `/healthz` SHALL need no cookie.

#### Scenario: Health while the store is busy (`healthz_answers_while_store_is_busy`)
- **WHEN** the store thread is held busy by a test hook
- **THEN** `/healthz` still answers

#### Scenario: Health under full CPU load (acceptance check, task 8.4)
- **WHEN** every CPU core is saturated by a load generator
- **THEN** `/healthz` answers within 1 s

### Requirement: Exactly-Once Delivery Under Concurrency
Concurrent claimers in separate processes SHALL each get distinct answers, so every answer is acked exactly once.

#### Scenario: Eight claimers, fifty answers (`concurrent_claimers_get_each_answer_once`)
- **WHEN** 50 answers are submitted and 8 concurrent clients each loop claim then ack until a claim comes back empty
- **THEN** together they ack all 50 ids, with no duplicates

### Requirement: Session Routes
The socket SHALL serve `POST /signals` (record a lifecycle signal with `{session, folder, records_dir, signal, keep_turn?, path?, host_ref?, host?}`, reply 204) and `GET /sessions/{id}` (a session's status, including `run_open`), with the same authentication and error shape as the other routes. `POST /sessions/hook` SHALL NOT be served, and `GET /sessions/hook` SHALL be the status of the session whose id is `hook`, like any other id.

#### Scenario: Record then read (`session_routes_over_socket`)
- **WHEN** a client posts a `start` signal with a `path` to `POST /signals` and then reads `GET /sessions/{id}`
- **THEN** it gets the session's status with `turn: "idle"` and `run_open: false`

#### Scenario: Old names refused (`old_hook_route_and_fields_are_refused`)
- **WHEN** a client posts to `POST /sessions/hook`, publishes with `config_dir`, or posts a signal with `event`
- **THEN** the first gets 404 `not_found` and the others 422 `invalid_data`, and nothing is written

#### Scenario: Host reference on the socket (`signal_route_takes_host_ref`)
- **WHEN** a client posts a signal with a good `host_ref`, one with `host_ref: null`, and one with `host_ref: "a/b"`
- **THEN** the first two get 204 and the third 422 `invalid_data` naming `host_ref`

### Requirement: Events Stream Names a Session
`GET /events` SHALL accept an optional `session` query parameter; with it, the subscriber counts as a connected `wait` for that session. A bad `session` value SHALL get 422 `invalid_data` naming `session` before the stream starts. The stream SHALL send a keep-alive comment every 15 s, so a closed subscriber is noticed.

#### Scenario: Bad session on the stream (`events_with_bad_session_is_422`)
- **WHEN** a client opens `GET /events?session=--x`
- **THEN** it gets 422 `invalid_data` naming `session`, and no stream

#### Scenario: Stream without a session (`events_without_session_counts_for_none`)
- **WHEN** a client opens `GET /events` with no `session`
- **THEN** no session's status reports `waiting: true` because of it

### Requirement: Page Delete Route
`DELETE /pages/{id}` with the body `{session, force?}` SHALL delete the page for that session under the `page-store` and `answers` rules, reply `{id, last_version}`, and log one INFO line with the route and page id. A bad `session` SHALL get 422 `invalid_data` naming `session`, and an unknown body field SHALL be refused as `invalid_data`. A socket delete SHALL never discard a Held answer.

#### Scenario: Delete then read (`delete_page_over_socket`)
- **WHEN** the owning session deletes a page over the socket and then reads `GET /pages/{id}`
- **THEN** the delete replies `{id, last_version}` and the read gets 404 `not_found`

#### Scenario: Refusals over the socket (`delete_refusals_over_socket`)
- **WHEN** a socket delete comes from another session, targets a work page without `force`, targets a page with a Held answer, carries `session: "--x"`, or carries an unknown body field
- **THEN** they get 409 `not_owner`, 409 `protected`, 409 `answers_pending` with detail `answers_pending: held=1 claimed=0`, 422 `invalid_data` naming `session`, and 422 `invalid_data`

#### Scenario: Delete logs ids only (`delete_logs_ids_and_codes_only`)
- **WHEN** a page is deleted and another delete is refused
- **THEN** the log names the route and page id for the delete and the route, page id and code for the refusal, and holds no title or data

### Requirement: Reply Route
Besides the routes in "Socket Routes", the socket SHALL serve `POST /pages/{id}/replies` with the body `{session, to, client_id, text}`, with the same authentication and error shape. It SHALL store the session's reply under the `answers` reply rules and answer `{id, thread}`. It SHALL log one INFO line with the route, the page id and the reply id, and a refusal the route, page id and code, never the text.

#### Scenario: Reply then read (`reply_over_socket`)
- **WHEN** the owning session posts a reply to a person-made message, then posts it again with the same client id
- **THEN** both get 200 with the same `{id, thread}`, and the browser's page read lists one reply

#### Scenario: Reply logs ids only (`reply_logs_ids_and_codes_only`)
- **WHEN** a reply holding a unique marker is stored, and another is refused
- **THEN** the log names the route, page id and reply id for the first and the route, page id and code for the second, and holds no marker

### Requirement: Reply Route Errors
The reply route SHALL refuse, storing nothing: an undecodable page id or a bad `session` with 422 `invalid_data` naming `id` or `session`; a missing or unknown body field with 422 `invalid_data`; a bad client id, target or text with 422 `invalid_data` naming `client_id`, `to` or `text`; text over 4,000 characters with 413 `too_large`; an unknown page with 404 `not_found`; another session's page with 409 `not_owner`; a reused client id with 409 `client_id_reused`.

#### Scenario: Refusals over the socket (`reply_refusals_over_socket`)
- **WHEN** replies are posted with `session: "--x"`, an extra field, `to` naming a Submit, blank text, 4,001 characters, an unknown page, another session's page, and a used client id with other text
- **THEN** they get 422 naming `session`, 422 `invalid_data`, 422 naming `to`, 422 naming `text`, 413 `too_large`, 404 `not_found`, 409 `not_owner` and 409 `client_id_reused`

### Requirement: Thread Route
The socket SHALL serve `GET /pages/{id}/threads/{answer}?session=`, answering `{thread, entries}` per answers "Reading a Thread", read-only and sending no event. Refusals, 422 `invalid_data` unless noted: a missing or bad `session` (naming `session`); an undecodable page id or answer id (naming `id` or `answer`); an answer with no thread (naming `answer`); an unknown page 404 `not_found`; another session's page 409 `not_owner`. It SHALL log the route, page id and entry count only.

#### Scenario: Read over the socket (`thread_over_socket`)
- **WHEN** the owning session reads a thread with two replies, then another session reads it, then the owner reads one for a Submit's id
- **THEN** the first gets `{thread, entries}` with three entries in order, the second 409 `not_owner`, and the third 422 naming `answer`, and no event is sent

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

### Requirement: Asset Upload Route
`POST /assets` on the socket SHALL take the body as the raw bytes of one image, whatever its `Content-Type`, apply page-store's Image Upload Checks, and Images Stored Once by Content, and reply 200 with `{asset, media_type, width, height, bytes, existing}`: `asset` the SHA-256 as 64 lowercase hexadecimal characters, `media_type` `image/png`, `image/jpeg` or `image/webp`.

#### Scenario: Upload over the socket (`asset_upload_over_socket_returns_its_id`)
- **WHEN** a 300 by 200 PNG is posted to `POST /assets` with the token, then posted again
- **THEN** both replies are 200 with the SHA-256 of the bytes, `image/png`, `300`, `200` and the byte count, the first with `existing: false` and the second with `existing: true`

### Requirement: Asset Upload Refusals
A body over 2 MiB SHALL get 413 `too_large: asset` before the store is called, and an empty body 422 `invalid_data: body`. The route SHALL need the peer check and token of every socket route, and SHALL be socket-only: loopback TCP answers it 404. Its logs SHALL hold the route, the asset id and the code only.

#### Scenario: Refusals (`asset_upload_refusals_over_socket`)
- **WHEN** `POST /assets` gets a body of 2 MiB plus one byte, an empty body, a GIF, or a PNG with no token, each body holding the marker text `ao-marker-7f3`
- **THEN** they get 413 `too_large: asset`, 422 `invalid_data: body`, 422 `invalid_data: body` and 401, nothing is stored, and the service log names `/assets` and each code but never holds `ao-marker-7f3`

#### Scenario: Socket only (`asset_upload_route_is_socket_only`)
- **WHEN** a paired browser posts a 1 KiB PNG to `POST /assets` and `POST /api/assets` on loopback TCP
- **THEN** both get 404 `not_found` and nothing is stored

### Requirement: Quiet Sessions Route
The socket SHALL serve `GET /quiet-sessions`, returning `{sessions: [...]}`: the store's quiet session candidates that have no connected `wait` at that moment and whose host isn't one the service wakes, in the store's order and with its fields. It SHALL have the same authentication and error shape as the other routes, and SHALL NOT be served on loopback TCP. Its log line SHALL carry the route (`quiet_sessions`) and the number of sessions (`sessions=n`) only.

#### Scenario: Listening sessions left out (`quiet_sessions_route_leaves_out_connected_waits`)
- **WHEN** two sessions own open pages, one has an `/events?session=` subscriber, and a client reads `GET /quiet-sessions`
- **THEN** only the other is returned, and both are once the subscriber disconnects

#### Scenario: Wait during the read (`quiet_sessions_route_counts_waits_after_the_read`)
- **WHEN** a session's `wait` connects while the route's store read is held up
- **THEN** that session is left out

#### Scenario: Socket only (`quiet_sessions_route_is_socket_only`)
- **WHEN** `GET /quiet-sessions` is called on the socket without the token, and `GET /quiet-sessions` and `GET /api/quiet-sessions` are called on loopback TCP by a paired browser
- **THEN** the first gets 401 `unauthorized`, the second the app shell with no session data, as any unknown address does, and the third 404 `not_found`

#### Scenario: Log line (`quiet_sessions_route_logs_a_count_only`)
- **WHEN** the route returns a session with a reference and a titled page
- **THEN** the log holds the route and the count, and neither the title, the reference nor the label

#### Scenario: Hosts that need no wait (`quiet_sessions_route_leaves_out_hosts_the_service_wakes`)
- **WHEN** a Claude Code session and a Codex session each own an open page with no `wait`
- **THEN** only the Claude Code session is returned

### Requirement: Refusals About a Reason Say What to Do
`MissingWhy` and `StrayWhy` SHALL map to the codes `missing_why` and `stray_why` and HTTP 422. Their `detail` SHALL be the code, the path and one fixed sentence, so an agent whose skill doesn't know the field can fix the page: for the first, that every recommended option needs a `why`, what it holds, and not to drop `recommended` instead; for the second, to set `recommended` if this is the pick. It SHALL hold no page data.

#### Scenario: Refused publishes (`publish_refusals_about_a_why_say_what_to_do`)
- **WHEN** `agent-office publish` sends a recommended option with no `why`, then a `why` on an option that isn't recommended
- **THEN** each exits 3 with its code and the path; the first says `full sentences`, `beats the other options`, `what it costs`, `would change your pick`, `fragment isn't enough` and `don't drop`, the second to set `recommended`, and neither holds the page's text

### Requirement: Refusals About Unclear Buttons Say What to Do
`UnclearChoice` SHALL map to the code `unclear_choice` and HTTP 422. Its `detail` SHALL be the code, the path and one fixed sentence, one for asks and one for drafts, that is enough for an agent whose skill doesn't know the fields: for asks, both kinds of card, when each is used, their fields, and what `confirmOnly` is for; for drafts, `recommend`, its two values and its `why`. It SHALL hold no page data.

#### Scenario: Refused publishes (`publish_refusals_about_unclear_buttons_say_what_to_do`)
- **WHEN** `agent-office publish` sends an ask as agents wrote it before the change, then two drafts without `recommend`
- **THEN** each exits 3 with `unclear_choice` and the path; the first names `ifRejected`, `effect`, `why`, `confirmOnly`, `never to skip writing effects`, `only for a change you recommend`, every refused name and where background goes, the second `recommend`, `approve` and `skip`, and neither holds the page's text

#### Scenario: The refusal is enough (`cards_written_from_the_refusal_publish`)
- **WHEN** the refused ask is written again as each kind of card the refusal describes, and as a fact to confirm
- **THEN** all three publish

### Requirement: Requests Name Their Host
`POST /signals` and `POST /pages` SHALL take an optional `host`, the id of the agent host the session runs in. Without it, or with null, the host SHALL be `claude-code`, so a client from before this field keeps working. A malformed one SHALL get 422 `invalid_data` naming `host`. A well-formed id this build doesn't know SHALL be stored as it is.

#### Scenario: Default and named (`host_defaults_to_the_first_host_over_socket`)
- **WHEN** a client posts a signal and a page without `host`, a signal with `host: null`, and a signal and a page with `host: "other-host"`, each for its own session
- **THEN** all succeed, the first three sessions read `claude-code` in the database and the others `other-host`

#### Scenario: Refused (`malformed_host_is_422_over_socket`)
- **WHEN** a signal and a publish carry `host: "Bad Host"`
- **THEN** each gets 422 `invalid_data` naming `host`, and nothing is written

### Requirement: A Refused Type Change Says What to Do
`TypeChangeRefused` SHALL map to the code `type_change_refused` and HTTP 409. Its `detail` SHALL be the code and one fixed sentence that names the page's type and what to do: for checks and work, to use a new id; for another session's page, to use another id, or to publish it in its own type first to take it over. It SHALL hold no page data.

#### Scenario: Refused publishes (`type_change_refusals_say_what_to_do`)
- **WHEN** `agent-office publish` sends a work page as options, and another session's options page as a plan
- **THEN** each exits 3 with `type_change_refused`; the first names `work` and says `new id`, the second names `options` and says `publish it as` and `another id`, and neither holds the page's title or text

### Requirement: Settings Route
The socket SHALL serve `GET /settings`, returning `{ask_on_pages: {on}}`, with the same authentication and error shape as the other routes. It SHALL serve no route that changes the setting.

#### Scenario: Read only (`settings_route_is_read_only_over_socket`)
- **WHEN** a client reads `GET /settings`, then posts to `/settings` and `/settings/ask-on-pages`
- **THEN** the first gets the setting, the others are refused, and the setting is unchanged

### Requirement: Inner Session Route
`POST /signals` SHALL take an optional `outer_session`; a signal without it means none, and a malformed one SHALL get 422 `invalid_data` naming it. The socket SHALL serve `GET /inner-session?a=&b=`, answering `{"inner": id}`, or `{"inner": null, "reason": "unknown" | "contradiction"}`, per session-tracking "Which of Two Sessions Is Inside". It SHALL change nothing, and SHALL NOT be served on loopback TCP.

#### Scenario: Recorded, then read (`inner_session_over_socket`)
- **WHEN** a signal for one session carries another's id as `outer_session`, that one has sent a signal too, and a client asks about the pair, then about two unknown ids, then with a bad id
- **THEN** it gets the first session, then null with `unknown`, then 422 naming `a` or `b`
