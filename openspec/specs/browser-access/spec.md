# browser-access Specification

## Purpose

Who may use the browser side and how: one-use pairing codes, browser sessions and their cookie, the checks on every loopback TCP request, the response headers including the strict CSP, and serving the app shell embedded in the binary.

## Requirements

### Requirement: Pairing Codes
The service SHALL make a pairing code only on request over the owner-only socket. A code SHALL be 32 random bytes from the OS in unpadded base64url (43 characters), valid for 10 minutes and usable once. The store SHALL keep only its SHA-256 hash.

#### Scenario: Code made over the socket (`pair_code_is_43_chars_and_stored_hashed`)
- **WHEN** a socket client calls `POST /pair-codes`
- **THEN** it gets a 43-character base64url code, and `pair_codes` holds its SHA-256 hash, never the code

#### Scenario: Expired code (`expired_pair_code_is_refused`)
- **WHEN** a code is redeemed more than 10 minutes after it was made
- **THEN** it is refused and no browser session is created

#### Scenario: Code used twice (`pair_code_redeems_once`)
- **WHEN** a code that has already been redeemed is redeemed again
- **THEN** the second redeem is refused and no second browser session is created

### Requirement: Redeeming a Code Sets the Session Cookie
`POST /api/pair {code}` SHALL, for a valid unused code, mark it used, create a browser session whose token is 32 random bytes in unpadded base64url, store only the token's SHA-256 hash, and set the cookie `ao_session=<token>; HttpOnly; SameSite=Strict; Path=/api; Max-Age=2592000`. A code that is unknown, used or expired SHALL get 401 `unauthorized` and set no cookie. Marking the code used and creating the session SHALL happen in one transaction.

#### Scenario: Pairing sets the cookie (`pair_sets_httponly_strict_cookie_on_api_path`)
- **WHEN** the UI posts a valid code
- **THEN** the reply sets `ao_session` with HttpOnly, SameSite=Strict, `Path=/api` and `Max-Age=2592000`, and `browser_sessions` holds the token's hash, never the token

#### Scenario: Bad code (`pair_with_unknown_code_is_401`)
- **WHEN** the UI posts a code that was never made
- **THEN** it gets 401 `unauthorized` and no `Set-Cookie`

### Requirement: Browser Session Lifetime
A browser session SHALL be valid while it was last used within the last 30 days. Each request with a valid cookie SHALL update `last_seen_ms` at most once every 60 s, and the reply to a request that updates it SHALL set the cookie again with a fresh `Max-Age=2592000`. Several browser sessions MAY be valid at once. The hourly prune SHALL delete browser sessions idle for 30 days and pairing codes that are used or expired.

#### Scenario: Idle session expires (`session_idle_30_days_is_401`)
- **WHEN** a request carries the cookie of a session last used more than 30 days ago
- **THEN** it gets 401 `unauthorized`

#### Scenario: Use extends the session (`session_use_updates_last_seen_at_most_once_a_minute`)
- **WHEN** a session makes several requests within 60 s
- **THEN** `last_seen_ms` is written once, and a request after 60 s writes it again

#### Scenario: Cookie refreshed with use (`active_session_cookie_is_refreshed`)
- **WHEN** a request arrives more than 60 s after the session was last used
- **THEN** the reply sets `ao_session` again with `Max-Age=2592000`, and a request within 60 s of that sets no cookie

#### Scenario: Prune removes dead sessions and codes (`prune_removes_idle_sessions_and_spent_codes`)
- **WHEN** the prune runs with an idle session, a used code, an expired code and a live code
- **THEN** only the live code remains

### Requirement: Every Browser API Route Needs the Cookie
Every `/api` route except `POST /api/pair` SHALL require a valid `ao_session` cookie, or get 401 `{code: "unauthorized", detail}`. Cookies are not port-scoped, so another server on 127.0.0.1 can set its own `ao_session`, which the browser may send first: the first four `ao_session` values that have a token's shape SHALL be checked in order, and the request SHALL go on with the first valid one.

#### Scenario: No cookie (`api_without_cookie_is_401`)
- **WHEN** `GET /api/pages` is requested without a cookie, or with a cookie whose hash is unknown
- **THEN** it gets 401 `unauthorized`

#### Scenario: A shadowing cookie (`shadowing_cookie_does_not_lock_out`)
- **WHEN** the request carries a well-shaped unknown `ao_session` before the valid one
- **THEN** it goes on with the valid session

#### Scenario: At most four values (`session_cookie_values_are_capped`)
- **WHEN** five well-shaped unknown `ao_session` values come before the valid one
- **THEN** it gets 401 `unauthorized`

### Requirement: Host, Origin and Header Checks
Every TCP request SHALL carry `Host` exactly `127.0.0.1:<port>`, else get 421 `{code: "bad_host"}`. A request carrying an `Origin` header SHALL match `http://127.0.0.1:<port>` exactly, and every `/api` request other than GET SHALL carry one, else get 403 `{code: "forbidden"}`. Every `/api` request SHALL carry `X-Agent-Office: 1`, else get 403 `{code: "forbidden"}`. These checks SHALL run before the cookie check and before any route, and refusals SHALL be logged at debug level only.

#### Scenario: Rebinding host (`wrong_host_is_421`)
- **WHEN** a request arrives with `Host: evil.example:4790` or `Host: localhost:<port>`
- **THEN** it gets 421 `bad_host` and no route runs

#### Scenario: Foreign origin (`foreign_origin_is_403`)
- **WHEN** a `POST /api/pages/{id}/answers` carries `Origin: http://evil.example`, or no `Origin`
- **THEN** it gets 403 `forbidden` and nothing is stored

#### Scenario: Missing header (`api_without_custom_header_is_403`)
- **WHEN** an `/api` request with a valid cookie lacks `X-Agent-Office: 1`
- **THEN** it gets 403 `forbidden`

### Requirement: Strict CSP
Every TCP response SHALL carry exactly this `Content-Security-Policy`: `default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue`.

#### Scenario: CSP on the shell (`csp_header_is_exact_on_the_shell`)
- **WHEN** the browser loads `/`
- **THEN** the reply's `Content-Security-Policy` is exactly the string above

### Requirement: Security and Cache Headers
Every TCP response SHALL also carry `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `X-Frame-Options: DENY` and `Cross-Origin-Opener-Policy: same-origin`. HTML and `/api` replies SHALL be `Cache-Control: no-store`; hashed assets SHALL be `public, max-age=31536000, immutable`.

#### Scenario: Headers on the shell (`shell_carries_csp_and_security_headers`)
- **WHEN** `GET /` is requested
- **THEN** the reply carries the exact CSP and the four other headers, and `Cache-Control: no-store`

#### Scenario: Headers on errors and the API (`errors_and_api_carry_csp`)
- **WHEN** a 404, a 401 and a `GET /api/pages` reply are read
- **THEN** each carries the same CSP

### Requirement: Embedded App Shell
The service SHALL serve the built UI from files embedded in the binary: `index.html` for `/` and for any GET path outside `/api/`, `/assets/` and `/healthz`, and the hashed files under `/assets/`. An unknown asset SHALL get 404. A debug build made without a built UI SHALL serve a one-page "UI not built" notice in its place; a release build SHALL fail to compile without it.

#### Scenario: Deep link serves the shell (`deep_link_serves_index_html`)
- **WHEN** `GET /pages/plan-1` is requested
- **THEN** the reply is the shell's `index.html`

#### Scenario: Unknown asset (`unknown_asset_is_404`)
- **WHEN** `GET /assets/nope.js` is requested
- **THEN** it gets 404

### Requirement: Browser Secrets Never Logged or Shown
Pairing codes, session tokens and their hashes SHALL never appear in logs, error details, the process list or socket replies other than the one `POST /pair-codes` reply.

#### Scenario: Pairing logs nothing secret (`pairing_logs_no_codes_or_tokens`)
- **WHEN** a code is made, redeemed, refused and a session is used
- **THEN** the service log contains none of the code, the token or either hash

### Requirement: A Native Client Pairs in One Process
A native client of the Owner Channel, such as the status menu, SHALL get its pairing code over the agent socket and redeem it with `POST /api/pair` in the same process, with the code held only in memory between the two calls. The code and the session token SHALL never be put in a process's arguments, a URL, any output, a log, a file or the Keychain. The client SHALL meet the Host, Origin and header checks as a browser does, sending the cookie in its own `Cookie` header.

#### Scenario: Code and token stay in memory (`testPairingKeepsCodeAndTokenInMemory`)
- **WHEN** the menu's client pairs against a test socket server and a stubbed `/api/pair` in a temp home
- **THEN** the code appears only in the `/api/pair` request body, no file in the temp home changed but the server's own, and nothing the client logged holds the code or the token

### Requirement: WebAssembly Without Eval
Under the CSP, the UI SHALL be able to compile its own bundled WebAssembly, while JavaScript `eval` and `new Function` SHALL still be refused, and loading the app, the highlighter included, SHALL report no CSP violation.

#### Scenario: WebAssembly compiles, eval does not (`wasm_compiles_and_eval_stays_blocked_under_the_csp`)
- **WHEN** a paired page compiles a minimal WebAssembly module, then calls `eval('1')` and `new Function('return 1')`
- **THEN** the module compiles, and both calls throw an `EvalError`

#### Scenario: The highlighter loads cleanly (`app_load_reports_no_csp_violation_with_the_highlighter`)
- **WHEN** the app is opened and left until the root element's `data-ao-highlighter` reads `ready`
- **THEN** it reads `ready`, not `failed`, no `securitypolicyviolation` event fired and no CSP report appears in the console

### Requirement: Mock-Ups Draw Under the Strict CSP
The UI SHALL draw page images from bytes it fetched itself, with the `X-Agent-Office: 1` header, without any change to the Strict CSP and without any CSP violation: the bytes are decoded in the page and drawn on a canvas, so no image URL is ever loaded. No UI code SHALL set an image's source attribute or make an object URL for one.

#### Scenario: Bytes drawn on a canvas under the CSP (`bitmap_from_fetched_bytes_draws_under_the_csp`)
- **WHEN** a paired page, in a task of its own, decodes a 4 by 4 PNG held as bytes with `createImageBitmap` and draws it on a canvas, then reads back one pixel
- **THEN** the pixel has the PNG's colour, no `securitypolicyviolation` event fired, and the reply's CSP is exactly Strict CSP's string

#### Scenario: An object URL is refused (`blob_image_url_is_refused_under_the_csp`)
- **WHEN** the same page sets a new image element's source to an object URL of the same PNG
- **THEN** the image fails to load and one `securitypolicyviolation` event names `img-src`, which shows the first scenario's check can see a refusal

#### Scenario: Pages with mock-ups load cleanly (`mockup_pages_report_no_csp_violation`)
- **WHEN** an options page, a decisions page and a blocks page that use images are opened, and a full-size view is opened on each
- **THEN** every thumbnail and full-size image draws, and no `securitypolicyviolation` event fired and no CSP report appears in the console
