# Design: Add Browser UI (M2)

## Context

See `proposal.md` for why. Sources: the approved design `docs/specs/2026-12-03-agent-office-design.md` (Security; Answering; Real-Time Updates), the M2 section of `docs/roadmap.md` (slices S2.1–S2.7 and the acceptance list), `docs/reference/it-browser-and-security.md` §10 (what an MVP still needs), the owner's it-pages skill (`kit.html` layout and `examples/*.json`), and M1's main specs in `openspec/specs/` with the archived `add-core-service` design.

**Architecture.** The same service binary now also serves a single-page app and a cookie-protected JSON API on its loopback TCP port. The agent side is unchanged: agents still publish and take over the owner-only socket. The browser reaches the service only over TCP, through three layers in order: a Host, Origin and header guard; a cookie check (except for pairing); then the route. Every reply carries a strict CSP. The UI draws pages from data with ordinary components, so no agent-written script ever runs; reports are the one place agent HTML is drawn, and only after DOMPurify.

**Versions.** `web/package.json` lists exact versions (no ranges), the latest stable at implementation time, and `web/pnpm-lock.yaml` is committed; group 5 records the chosen majors in this file under Settled. Rust crates follow M1's pinning.

**Tech stack** (decided 12/3/2026, D1):
- **Service (Rust, added):** `include_dir` (embed `web/dist`), `base64` (base64url), `pulldown-cmark` (Markdown reports); `sha2` in `ao-core` (secret hashes) and as a dev-dependency of `agent-office` (its tests check stored hashes; the service hashes through `ao_core::hash_secret`).
- **UI (TypeScript, new):** Node 24 and pnpm (`packageManager` pinned in `web/package.json`); Vue 3 with single-file components (`<script setup lang="ts">`), `vue-router`, Vite with `@vitejs/plugin-vue`, TypeScript (strict) checked by `vue-tsc`, DOMPurify, `marked` (its lexer only), `ulid`; Vitest with jsdom and `@vue/test-utils` for unit tests; Playwright with Chromium for end-to-end tests. Chromium only, because Chrome is the owner's default browser (checked 12/3/2026).

## Goals / Non-Goals

**Goals:**
- The roadmap's M2 slices S2.1–S2.7 and its acceptance list, in full.
- Nothing an agent writes can run as script in the UI (design Anti-Goals).
- An answer is always tied to the version you saw; a stale one is refused and your choices survive.

**Non-Goals:**
- The unattended switch, Stop button and notifications (M4). The UI leaves room for them; it draws none.
- Agent-written pages, other devices, other browsers (design Non-Goals; Playwright runs Chromium only).
- Deleting, hiding or archiving pages from the UI (no M1 route exists; see Deferred).
- A sign-out button (see Deferred).
- Any change to the database schema: M1 created `browser_sessions` and `pair_codes`.

## Global Constraints

- **Clean room.** Follow `CLAUDE.md`. Never open It's source code, binary or repository. The it-pages kit is the owner's own work and may be read.
- **Network.**
  - Loopback only, the existing port: 4790 by default, `AGENT_OFFICE_PORT` override, `0` for tests (M1).
  - The only accepted `Host` is `127.0.0.1:<port>`, with `<port>` the bound port. `localhost` is refused, so the cookie lives on one host.
  - The only accepted `Origin` is `http://127.0.0.1:<port>`.
  - Custom header on every `/api` request: `X-Agent-Office: 1`.
- **Pairing and sessions.**

  | Item | Value |
  |---|---|
  | Pairing code | 32 random bytes from the OS, unpadded base64url (43 characters) |
  | Code life | 10 minutes, one use |
  | Session token | 32 random bytes from the OS, unpadded base64url |
  | Stored form of both | SHA-256, 64 lowercase hex characters |
  | Cookie | `ao_session=<token>; HttpOnly; SameSite=Strict; Path=/api; Max-Age=2592000` (no `Secure`: plain http on loopback) |
  | Session life | 30 days since last use (D1, 12/3/2026) |
  | `last_seen_ms` write | at most once per 60 s per session |

- **CSP (exact, on every TCP reply):**

  ```
  default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue
  ```

  Also on every TCP reply: `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `X-Frame-Options: DENY`, `Cross-Origin-Opener-Policy: same-origin`. `Cache-Control: no-store` on HTML and `/api`; `public, max-age=31536000, immutable` on `/assets/*`.
- **No inline anything.** No inline `<script>` or `<style>`, no `style="…"` attributes in markup, no `eval` or `new Function`. Styles set from code use the CSSOM (`el.style.x = …`), which the CSP allows. No `v-html`, `innerHTML`, `outerHTML`, `insertAdjacentHTML` or `document.write` anywhere in `web/src`; only DOMPurify parses HTML. Every `:href` and `:src` binding goes through `safeHref` (Vue sets attributes as given and does not filter URLs).
- **Vue and Trusted Types.** Vue's runtime creates its own Trusted Types policy named `vue` when it loads (a pass-through it uses for `v-html` and for static template HTML). Chrome reports a violation for any policy the CSP doesn't name, so the CSP names exactly two: `dompurify` and `vue` (the owner-approved fallback on d3, 12/3/2026, taken up front because plan review round 2 showed the condition always holds). The `vue` policy never touches agent data: `v-html` is banned, and `@vitejs/plugin-vue` builds with `template.compilerOptions.hoistStatic: false`, so our own templates are never inserted as HTML strings either. Never add a `default` policy. Any other dependency that needs a sink: stop and ask the owner.
- **Runtime-only Vue.** Bundling resolves `vue` to its runtime-only build, which has no template compiler and no `new Function`. No component uses a string `template:` option, and nothing aliases `vue` to `vue/dist/vue.esm-bundler.js`.
- **Limits (from M1, enforced again in the UI before sending):** answer data 32 KiB; message and comment text 4,000 characters; anchor quote 500 characters. All three are counted as Unicode scalar values (`Array.from(s).length`), matching Rust `chars()`. `/api` request bodies: 64 KiB.
- **Timing overrides.** M1's overrides stay; this change adds `AGENT_OFFICE_PRUNE_MS` (prune interval, tests only, read in every build).
- **Timings.** Event stream reconnect: 250 ms doubling to 5 s. Outbox retry: 1 s doubling to 30 s, and at once on reconnect. Page load: under 200 ms at the 95th percentile over 20 loads (roadmap).
- **Rendering.** Agent strings are text, never markup. Links and images: http, https and mailto only. Markdown fields (below) are drawn by the UI from `marked` lexer tokens.
- **Logs.** Ids and error codes only (M1). Never cookies, codes, tokens, hashes, titles, data or answer text. Host, Origin and header refusals, and TCP 404s, log at debug only: any web page can send requests to loopback.
- **Secrets.** No pairing code or token in any process's arguments, in a log, or on disk unhashed. Tests use a temporary home and port 0.
- **Git.** Commits are never signed. No absolute local paths in commits, docs or comments.

## Review Focus

1. **A hostile page or report tries to run script.** Agent strings in every field (including every `:href` binding), Markdown with raw HTML and `javascript:` links, and a report full of `<script>`, handlers, SVG, forms and frames run nothing, create no element from agent HTML outside the sanitiser, and cause no CSP violation other than the blocked `<base>` described in D10. Groups 6 and 9.
2. **Another website talks to the service.** DNS rebinding (wrong Host), cross-site POSTs (wrong or missing Origin, no custom header), and cookie-less calls all fail before any route runs; only the socket can mint a pairing code. Groups 2 and 3.
3. **An answer acts on something you didn't see.** Submit carries the version on screen; Submit waits for the newest known version; a stale answer is refused and your staged choices survive; carry-over never approves changed draft text unseen. Group 7.
4. **Nothing is sent twice or lost.** Retries reuse the client id; a reload keeps staged work; only person-made answers come from the browser, and the socket can never make one. Groups 3 and 7.
5. **Secrets stay secret.** Codes and tokens are stored hashed, never logged, and the pairing URL never sits in a process's arguments. Groups 1, 2 and 4.

## File Structure

```
crates/ao-core/src/browser.rs                 pairing codes and browser sessions (store calls, hashing)
crates/ao-core/tests/browser.rs
crates/agent-office/build.rs                  detects web/dist; sets cfg(ao_ui); fails a release build without it
crates/agent-office/src/service/browser_auth.rs  Host/Origin/header guard, cookie check, POST /api/pair, new_secret()
crates/agent-office/src/service/shell.rs      embedded assets, index fallback, response headers (CSP)
crates/agent-office/src/service/browser_api.rs   /api pages, page, answers, events; report rendering
crates/agent-office/src/service/{mod.rs,agent_api.rs}   TCP router wiring, POST /pair-codes, hourly browser prune
crates/agent-office/src/cli/open.rs           agent-office open
crates/agent-office/tests/browser_api.rs
web/package.json, pnpm-lock.yaml, tsconfig.json, vite.config.ts, index.html, playwright.config.ts
web/src/main.ts, App.vue, router.ts           entry, routes (/, /waiting, /pages/:id), header with Waiting count
web/src/types.ts                              M1 wire shapes
web/src/api.ts, events.ts, live.ts            fetch wrapper, fetch-based SSE reader, catch-up store
web/src/views/{PageList,Waiting,PageView,NotPaired}.vue
web/src/text/{Markdown.ts,links.ts}           Markdown tokens to elements (render function); scheme rule
web/src/pages/{PageHeader,QuestionCard,ResultBox,Options,Decisions,Plan,Draft,Checks,Work}.vue
web/src/answer/{types.ts,staged.ts,carry.ts,payloads.ts,outbox.ts}   staging, carry-over and marks, payloads and checks, retries
web/src/answer/{AnswerList,MessageBox}.vue
web/src/report/{sanitize.ts,ReportView.vue,anchor.ts,report.css}
web/src/app.css
web/src/**/*.test.ts                          Vitest
web/e2e/harness.ts                            spawns the service (temp home, port 0), CLI helpers, pairing
web/e2e/*.spec.ts                             Playwright
```

## Decisions

### D1. Owner Decisions (Decisions Page, 12/3/2026)

Answered on the `add-browser-ui-decisions` page on 12/3/2026: version d2 for seven rows, and version d3 for the two the owner redirected with Other (the framework and the package manager), asked again with their details. The approved design fixes only a TypeScript UI served by the service, live updates over WebSocket or server-sent events, and no Bun or Convex; it leaves the framework to the builder. The roadmap's more specific stack (Preact and Vite, SSE, DOMPurify, pulldown-cmark) was the build plan's pick and was never put to the owner, so version d2 asks about it explicitly. The plan below is written with the recommended answer for each question; any other answer is applied here before review.

| Question | Recommended | Answer |
|---|---|---|
| UI framework | Preact + Vite | Vue 3 + Vite: the owner chose Other ("I prefer if we use Vue") on d2 and confirmed Vue with its CSP details on d3 (12/3/2026). This reverses the roadmap's Preact |
| Live updates transport | Server-sent events (M1's stream) | Server-sent events (12/3/2026) |
| How reports become safe HTML | pulldown-cmark in the service, DOMPurify in the browser | As recommended (12/3/2026) |
| Package manager | pnpm (asked on d3 after the owner questioned npm) | pnpm (12/3/2026) |
| How the UI gets into the binary | Separate UI build step; Cargo embeds `web/dist/`; release fails without it, debug serves a notice | Separate build step (12/3/2026) |
| How long a paired browser stays paired | 30 days since last use; several browsers allowed | As recommended (12/3/2026) |
| Whether staged choices and draft edits survive a reload | Local storage per page until sent | As recommended (12/3/2026) |
| What a comment's anchor promises | The quote is the anchor; offsets are UTF-16 hints, not checked by the service | As recommended (12/3/2026) |
| How `agent-office open` starts the browser | `osascript -` with the URL on stdin | As recommended (12/3/2026) |
| A staged pick on an item whose content changed (plan page) | Clear it and highlight the item | Clear it (12/3/2026). This differs from the roadmap, which kept the pick |
| Vue's `vue` Trusted Types policy (plan page) | Allow `dompurify` and `vue` in the CSP | As recommended (12/3/2026) |
| Browsers in the end-to-end tests (plan page) | Chromium only | As recommended (12/3/2026) |

The last three rows were answered on the `add-browser-ui-plan` page (version p1), which also approved the plan on 12/3/2026.

### D2. Pairing Store (Task Group 1)

**Interfaces:**
- Consumes: M1's `Store`, the `browser_sessions` and `pair_codes` tables.
- Produces:

```rust
// crates/ao-core/src/browser.rs
pub const PAIR_CODE_TTL_MS: i64 = 10 * 60 * 1_000;
pub const BROWSER_IDLE_MS: i64 = 30 * 24 * 60 * 60 * 1_000;
pub const TOUCH_EVERY_MS: i64 = 60_000;
pub struct SecretHash(String);                    // 64 lowercase hex; constructed only by hash_secret
pub fn hash_secret(secret: &str) -> SecretHash;   // SHA-256 of the UTF-8 bytes
pub enum SessionCheck { Invalid, Valid, Refreshed }   // Refreshed: last_seen_ms was just written
impl Store {
  pub fn add_pair_code(&self, code: &SecretHash, now_ms: i64) -> Result<i64, Error>;   // returns expires_ms
  pub fn redeem_pair_code(&self, code: &SecretHash, session: &SecretHash, now_ms: i64) -> Result<(), Error>;
  pub fn check_browser_session(&self, session: &SecretHash, now_ms: i64) -> Result<SessionCheck, Error>;
  pub fn prune_browser(&self, now_ms: i64) -> Result<usize, Error>;
}
```

**Rules:**
- `redeem_pair_code` runs in one IMMEDIATE transaction: the code row must exist, have `used_ms` null and `expires_ms > now_ms`; it sets `used_ms`, inserts the session with `created_ms = last_seen_ms = now_ms`, and commits. Anything else returns `NotFound` and writes nothing.
- `check_browser_session` returns `Invalid` for an unknown hash or one with `last_seen_ms + BROWSER_IDLE_MS <= now_ms`. For a valid one it writes `last_seen_ms = now_ms` only when `now_ms - last_seen_ms >= TOUCH_EVERY_MS` and returns `Refreshed`; otherwise `Valid`.
- `prune_browser` deletes sessions idle for `BROWSER_IDLE_MS` and codes that are used or expired, and returns the count.
- None of these send events: browser sessions are in no view.
- Secrets are never in a `Debug` or `Display` output: `SecretHash` implements neither with its value.

### D3. Browser Access Layer (Task Group 2)

**Interfaces:**
- Consumes: D2; M1's `StoreHandle`, `AppState`, `status_for`, `ApiError`.
- Produces:

```rust
// service/browser_auth.rs
pub const COOKIE: &str = "ao_session";
pub const HEADER: &str = "x-agent-office";
pub fn new_secret() -> std::io::Result<String>;          // 32 OS-random bytes, unpadded base64url
pub async fn guard(State<Guard>, Request, Next) -> Response;   // Host, Origin, header; before everything on TCP
pub async fn require_browser(State<AppState>, Request, Next) -> Response; // cookie check for /api except /api/pair
pub async fn pair(State<AppState>, body: Result<Bytes, BytesRejection>) -> Result<Response, ApiError>;   // POST /api/pair {code}, parsed as PairBody by M1's parse_body
pub struct Guard { pub port: u16 }
// service/shell.rs
pub const CSP: &str = "…exact string from Global Constraints…";
pub fn router() -> Router;                                // /, /assets/*, index fallback
pub async fn headers(Request, Next) -> Response;          // CSP and the other headers on every TCP reply
// service/agent_api.rs
pub fn tcp_router(state: AppState, port: u16) -> Router;  // replaces tcp_router(); /healthz + /api + shell
// socket: POST /pair-codes -> {code, expires_ms}
```

**Rules:**
- Layer order on TCP, outermost first: `headers` (so every reply, refusals included, carries the CSP), `guard`, then `/healthz` (no cookie), `/api/pair` (no cookie), `/api/*` behind `require_browser`, then the shell.
- `guard`: `Host` must equal `127.0.0.1:<port>` or the reply is 421 `{code: "bad_host", detail: "bad_host"}`. If `Origin` is present it must equal `http://127.0.0.1:<port>`; on `/api` a non-GET request must carry it; on `/api` every request must carry `X-Agent-Office: 1`. Otherwise 403 `{code: "forbidden", detail: "forbidden"}`.
- `require_browser` reads the `ao_session` cookie, hashes it, and calls `check_browser_session` on the store thread (since branch review, 12/3/2026: up to four well-shaped `ao_session` values, in the order sent, going on with the first valid one); `Invalid` or a missing cookie gets 401 `{code: "unauthorized", detail: "unauthorized"}`. On `Refreshed` the reply sets the same cookie again with a fresh `Max-Age=2592000`, so the browser keeps it for 30 days from last use, matching the server-side rule.
- `pair`: `{code}` with unknown fields refused (422). A `code` that isn't 43 base64url characters gets 401 without a store call. Otherwise `new_secret()` for the token, `redeem_pair_code`, and on success `204` with the `Set-Cookie` from Global Constraints. `NotFound` becomes 401.
- Socket `POST /pair-codes` (body `{}` or empty): `new_secret()`, `add_pair_code(hash_secret(code))`, reply `{code, expires_ms}`. It is behind M1's same-user and token checks like every socket route.
- **Embedding.** `build.rs` emits `cargo:rustc-check-cfg=cfg(ao_ui)` and `cargo:rerun-if-changed=../../web/dist`. If `web/dist/index.html` exists it emits `cargo:rustc-cfg=ao_ui`. If it is missing and `PROFILE` is `release`, it panics with: `web/dist is missing: run pnpm --dir web install --frozen-lockfile && pnpm --dir web build`. Under `cfg(ao_ui)` the shell embeds `web/dist` with `include_dir!`; otherwise it serves a fixed one-line notice page as `index.html` (D1).
- **Shell routes.** GET or HEAD only; any other method gets the JSON 404 `not_found` (logged at debug only), as M1's TCP fallback does. `/assets/<file>` serves the embedded file with a `Content-Type` from its extension (`.js` `text/javascript`, `.css` `text/css`, `.svg` `image/svg+xml`, `.png`, `.woff2`, else 404). Any other path outside `/api/` and `/healthz` serves `index.html` as `text/html; charset=utf-8`.
- **Settled in implementation (12/3/2026).** `pair` reads its body through M1's `parse_body` rather than axum's `Json`, so refusals stay JSON `{code, detail}` (unknown fields: 422 `invalid_data`) and never echo parser text. `sha2` is a dev-dependency of `agent-office`, not a service dependency: the service hashes through `ao_core::hash_secret`.
- The hourly prune timer also runs `prune_browser` and logs `pruned_browser=n` at INFO when n > 0. A new timing override `AGENT_OFFICE_PRUNE_MS` (read in every build, intended for tests, like M1's `AGENT_OFFICE_SWEEP_MS`) shortens the prune interval.

### D4. Browser API Routes (Task Group 3)

**Interfaces:**
- Consumes: D3; M1's store calls `snapshot`, `waiting_on_you`, `page`, `answers_for_page`, `submit_answer`, `subscribe`.
- Produces (all JSON, snake_case):
  - `GET /api/pages` → `{boot, seq, pages: [PageSummary], waiting: [page id]}`, read in one store call.
  - `GET /api/pages/{id}` → `PageView` fields plus `answers: [AnswerView]` and, for reports, `report_html`. Id rules as on the socket (`InvalidData{path:"id"}`).
  - `POST /api/pages/{id}/answers` `{version, kind, client_id, data, anchor?}` → `{id}`; `made_by_person: true`.
  - `GET /api/events` → SSE of `Envelope`, exactly as the socket's `/events`.

```rust
// service/browser_api.rs
pub fn router() -> Router<AppState>;
pub fn render_report(format: &str, body: &str) -> String;  // markdown: pulldown-cmark (tables, strikethrough; task lists off); html: unchanged
```

**Rules:**
- `AnswerView` already omits claim tokens; the reply adds nothing else from the row (no `client_id`).
- `page()` and `answers_for_page()` are read in one store call, so the answers match the page's `(boot, seq)` (M1's position rule). Report Markdown is rendered after that call returns, on the request's task, never on the store thread. Nothing rendered is stored.
- Waiting on You ids come from `waiting_on_you()` in the same store call as `snapshot()`, so they match the position.
- The events handler reuses M1's SSE code (moved to a shared function if needed); behaviour is identical.
- Logs: the route, the page id once parsed, and the code, as on the socket.
- **Settled in implementation (12/3/2026).**
  - Task lists are off in `render_report` (lead decision, 12/3/2026): D10's DOMPurify allow-list has no `input`, so `- [x] done` renders as a list item with the literal text `[x] done`.
  - Client-id dedupe also matches who made the answer (person or agent): a browser and a socket submit can't share a client id on one page; a mismatch is `ClientIdReused` (MODIFIED `answers` requirement, test `same_client_id_from_other_channel_is_client_id_reused`).
  - A refusal's `detail` may name an unknown body field (M1's parser reports the path, as on the socket); logs never carry submitted text.

### D5. Open Command (Task Group 4)

**Interfaces:**
- Consumes: the socket route `POST /pair-codes` (D3); M1's CLI client and `service.json`.
- Produces: `agent-office open [<page-id>] [--print]` → `{"opened": true}` or `{"url"}`.

**Rules:**
- The page id is checked against `[a-z0-9-]{1,64}` before any request (exit 2).
- The URL is `http://127.0.0.1:<port>/#pair=<code>` or `http://127.0.0.1:<port>/pages/<id>#pair=<code>`, with `<port>` from `service.json` (missing file: exit 4).
- Before launching, the URL must match `^[A-Za-z0-9:/.#=_-]+$`, so nothing in it can end the AppleScript string; otherwise exit 1.
- Launch: spawn `/usr/bin/osascript -` with stdin piped, write `open location "<url>"\n`, close stdin, wait; a non-zero exit is exit 1 with `{"code": "launch_failed"}`. The URL is never an argument (D1).
- `--print` exists in debug builds only (the clap flag is compiled under `cfg(debug_assertions)`), so a release binary never prints a live code where an agent's transcript would keep it. The Rust `--print` tests are debug-only; the Playwright harness doesn't use `--print`, since it pairs through the socket (D6).
- Test seam: in debug builds only, `AGENT_OFFICE_TEST_OPENER` names a program to run in place of `/usr/bin/osascript` (same `-` argument and stdin), as M1 does with its test hooks.
- **Settled in implementation (12/3/2026).** `service.json` is read before `POST /pair-codes`, so a missing file mints no code. A URL that fails the character check is also exit 1 `launch_failed` (with a `detail`, as every CLI error has). The launcher's stdout and stderr are discarded, since an `osascript` error could quote the script and so the code. A launcher that can't be started is `launch_failed` too.
- **Settled in review (12/3/2026).** The launcher gets 30 s (`osascript` can wait on a browser's cold start); `try_wait` is polled until then, after which it is killed and reaped, and the command exits 1 `launch_failed` with detail `the launcher timed out`. In debug builds only, `AGENT_OFFICE_TEST_LAUNCH_TIMEOUT_MS` shortens the deadline for tests.

### D6. Web Scaffold and Live Data (Task Group 5)

**Interfaces:**
- Consumes: D3 and D4 routes.
- Produces (TypeScript):

```ts
// api.ts
export class ApiError extends Error { status: number; code: string }
export function api<T>(method: 'GET' | 'POST', path: string, body?: unknown): Promise<T>  // always sends X-Agent-Office: 1, credentials 'same-origin'
// events.ts
export function openEvents(onEnvelope: (e: Envelope) => void, onState: (s: 'open' | 'down' | 'unpaired') => void): () => void
export function shareEvents(onEnvelope: (e: Envelope) => void, onState: (s: 'open' | 'down' | 'unpaired') => void): () => void  // Web Lock leader + BroadcastChannel
// live.ts
export interface Listing { boot: string; seq: number; pages: PageSummary[]; waiting: string[] }
export function useListing(): { listing: Ref<Listing | undefined>; connected: Ref<boolean>; unpaired: Ref<boolean> }   // Vue composables
export function usePage(id: Ref<string>): { page: Ref<PageWithAnswers | undefined>; newestVersion: Ref<number>; reload(): Promise<void>; error: Ref<ApiError | undefined> }
// e2e/harness.ts
export async function startService(): Promise<Service>   // temp home, AGENT_OFFICE_PORT=0, waits for service.json
export async function pair(page: Page, svc: Service, path?: string): Promise<void>   // POST /pair-codes over the socket with the token file, then goto
export function cli(svc: Service, ...args: string[]): Promise<{ code: number; stdout: string }>
export async function restart(svc: Service): Promise<void>   // stops the service and starts it again on the same home and the port it first bound
```

**Rules:**
- `openEvents` reads `GET /api/events` with `fetch` and a stream reader (so the custom header is sent), parses `id:`/`data:` frames, and reports `down` on a drop; it reconnects with the backoff in Global Constraints. On a 401 or 403 it stops and sets `unpaired`. On every `open` the caller reads again.
- **One stream per browser.** Each tab asks for the Web Lock `ao-events` (`navigator.locks.request`, held for the tab's life). The tab that holds it runs `openEvents` and posts each envelope and each `open`/`down` to the `BroadcastChannel` `ao-events`; the others listen there. A tab that gains the lock opens the stream; every tab treats a leader change as `open` and reads again. Chrome allows six HTTP/1.1 connections per host and axum serves HTTP/1.1, so one stream per tab would stall a seventh tab. Both APIs need no CSP change.
- Catch-up (M1 Task 4 rule): events are buffered from `open`; after a read, apply only those with `seq` above that read's, for the same `boot`. The listing and the open page are separate reads, each filtering by its own `seq`. A different `boot` or a `resync` triggers a read. A `page_changed` or `answer_changed` re-reads the listing (coalesced to one read in flight) and, if it is the open page, the page.
- `usePage` tracks `newestVersion`: the highest version seen from the page read or any `page_changed` for it.
- Any 401 sets `unpaired`, which shows `NotPaired`.
- Routes: `/` page list (Waiting on You first, then all pages, newest `created_ms` first); `/waiting`; `/pages/:id`. The header shows "Waiting on You (n)" on every screen.
- `vite.config.ts` proxies `/api` to a running service for `pnpm --dir web dev` only; the dev server's own CSP is not the product's.
- The Playwright harness builds nothing: the acceptance steps build the UI and the binary first. It runs `AO_BIN` if set, else `target/debug/agent-office`; the load-time test also runs against the release binary (`AO_BIN=target/release/agent-office`), pairing through the harness's own socket call (`POST /pair-codes` with the token file), since a release binary has no `--print`.
- `restart` reuses the first bound port (`AGENT_OFFICE_PORT=<port>`), so the page's origin and cookie stay valid.
- **Settled in implementation (12/3/2026).** Chosen majors, pinned exactly in `web/package.json`: Vue 3, vue-router 5, Vite 8, `@vitejs/plugin-vue` 6, TypeScript 6, vue-tsc 3, DOMPurify 3, marked 18, ulid 3, Vitest 5, jsdom 31, `@vue/test-utils` 2, `@playwright/test` 1, `@types/node` 24 (Node 24's types, for the harness and configs); pnpm 12. TypeScript 7 is the native compiler and ships no JavaScript API, and vue-tsc's Volar needs `typescript <7`, so TypeScript is the newest 6.x. Vue is 3.5.46, not 3.5.47: 3.5.47 was published the same day and is inside pnpm's minimum release age, and taking it would have meant committing an exclusion. No dependency needs an install script, so there is no `web/pnpm-workspace.yaml`.
- **Settled in implementation (12/3/2026), interfaces.** Beyond the signatures above:
  - `api.ts` also exports `unpaired` (a `Ref<boolean>`: set by any 401, cleared by any success) and `HEADERS`. A network failure rejects with `ApiError` status 0, code `network`; an error reply without the `{code, detail}` body gets code `http_<status>`. A 204 resolves to `undefined`.
  - `events.ts` exports `type StreamState = 'open' | 'down' | 'unpaired'`. The backoff goes back to 250 ms once a stream has opened.
  - `shareEvents` lives in `share.ts`, with `notifyPaired()`: a leader whose stream stopped as `unpaired` holds the lock, so a successful pairing in any tab tells it (directly and over the channel) to open the stream again; its `open` then makes every tab read again.
  - `live.ts` exports `createLive(source, request)`, which builds `useListing` and `usePage` over any event source and request function (the tests pass fakes); the module's `useListing` and `usePage` are `createLive(shareEvents, api)`'s. Every view reads once when first used and again on each `open`. `connected` starts `true` and turns `false` only on `down`: a tab that joins after the leader's stream opened hears nothing until the next change of state.
  - `router.ts` exports `makeRouter()`, called after `main.ts` has removed the `#pair=` fragment, since `createWebHistory` records the address it starts on.
  - The harness also exports `stopService(svc)`, `publish(svc, id, type, title, data?)` (writes the data to a file in the service's temporary folder, publishes as `SESSION`) and `SESSION`; `Service` is `{tmp, home, port, origin, proc}`. Services and CLI runs get `CLAUDE_CONFIG_DIR` inside the temporary folder, and `restart` stops the service with SIGKILL.
- **Settled in review (12/3/2026).**
  - A view's read that fails with a network error or a 5xx is tried again after 1 s, doubling to 5 s, until it succeeds; a new trigger reads at once, and closing the view cancels the retry. A 4xx is not retried.
  - The stream's backoff goes back to 250 ms only after a stream has delivered an event or stayed up for 5 s, so a stream that opens and drops at once keeps backing off. A frame that can't be parsed, or an `onEnvelope` that throws, aborts that response before the retry.
  - `shareEvents` takes a third callback, `onPaired`: every tab that hears `paired` reads every view again (as on `open`), so a Not Paired tab recovers even when the leader's stream stayed open. A joining tab posts `hello`; a leader whose stream is `down` or `unpaired` answers with that state (an `open` stream needs no answer, since a tab assumes the stream is up).
  - `vite.config.ts` sets `build.assetsInlineLimit: 0`, so no asset becomes a `data:` URI, which the CSP would block. `build_never_stringifies_static_templates` reads the compiler options the build gives `@vitejs/plugin-vue` and compiles a long static template with them (no `createStaticVNode`), and with `hoistStatic: true` to show the check can fail. It checks the options, not the built bundle, because minifying renames `createStaticVNode` in `web/dist`.

### D7. Page Types and Safe Rendering (Task Group 6)

**Interfaces:**
- Consumes: D6.
- Produces:

```ts
// text/links.ts
export function safeHref(url: unknown): string | null     // http:, https:, mailto: (any case, no leading space) or null
// text/Markdown.ts
export const Markdown: Component<{ text: string }>   // defineComponent with a render function: marked.lexer tokens -> h() vnodes; text only ever as children strings
// answer/types.ts (types only, created here; group 7 implements the functions that use them)
export interface Staged { /* as in D8 */ }  export type Marks = Record<string, 'new' | 'changed'>
// pages/*.vue: props { page: PageWithAnswers; staged: Staged; marks: Marks; closed: boolean }, emits { stage: [s: Staged] }
```

**Rules:**
- **Markdown fields:** `summary`, `questions[].why`, `options[].summary`, `sections[].body`, `asks[].change`, `asks[].reason`, `asks[].risk`, `drafts[].why`, `drafts[].text` when it renders as Markdown (kit rule: `markdown: true`, or not editable and `markdown` not false), `steps.*.detail`, `items.*.next`, `result.text`. Every other field is plain text.
- The Markdown renderer handles paragraphs, headings, emphasis, strong, code spans, fenced code, block quotes, ordered, unordered and nested lists, tables, links, horizontal rules and line breaks. `html` tokens render as literal text; `image` tokens render as a link to the image URL (scheme rule) with the alt text; a link whose `safeHref` is null renders as its text.
- Layout and wording follow the it-pages kit (`kit.html`): option cards with pros and cons and a Recommended tag, the Other option with its text box, the note box, decision cards with choices and per-ask note, plan sections with their questions inline and "Other Decisions", the Approve Plan / Request Changes verdict, draft cards with the character counter, Edit Text toggle and Reset to Agent Text, checks with the pass count and step states, and the work board's Waiting on You, In Progress and Done sections with Stale tags.
- Defaults applied here: `other` true, `allowNote` true, `choices` Approve, Reject and Defer, `doneDays` 14, `staleHours` 48, `submitLabel` "Submit Decisions" (options, decisions) or "Submit Review" (plan, draft).
- `expires` shows as "Answer by m/d/yyyy"; `item` as "For <link>"; `result` rows show outcome tags.
- Closed (`state.closed`): choices and Submit disabled, `result` shown.
- **Settled in implementation (12/3/2026), interfaces.** Beyond the signatures above:
  - `text/SafeLink.ts`: `SafeLink` (render function, prop `href`) draws every link from page data: an `<a target="_blank" rel="noopener noreferrer">` when `safeHref` accepts it, else a `<span>` of its content. It and `Markdown.ts` are the only places that set `href`; nothing sets `src`.
  - `text/format.ts`: `shortDate('YYYY-MM-DD')` → `m/d/yyyy`; `shortTime(iso | ms)` → local `m/d/yyyy h:mm am` (for group 8's answer rows too).
  - `pages/shapes.ts` holds the typed data and state shapes (`OptionsData`, `DecisionsData`, `PlanData`, `DraftData`, `WorkData`, `QuestionState`, `ChecksState`, `WorkState` and their parts); D8's `PageData` is these. `pages/defaults.ts` reads raw `page.data`/`page.state` into them with the defaults applied (`optionsData`, `decisionsData`, `planData`, `draftData`, `workData`, `commonData`, `questionState`, `checksState`, `workState`), plus `draftIsMarkdown`, `draftLength` and `submitLabel(type, data)`. A draft's `editable` defaults to true.
  - `pages/stage.ts`: pure `Staged` updates for the `stage` event (`pick`, `pickOther`, `setOther`, `setNote`, `setVerdict`, `setDraftText`, `resetDraft`) and the key helpers `questionKey`, `askKey`, `draftKey`, `sectionKey` and `PAGE`. `pages/MarkTag.vue` draws a New or Changed tag; `pages/WorkRow.vue` draws one work-board row.
  - `PageHeader` takes `{page}`, `ResultBox` `{result}`, `QuestionCard` `{question, staged, mark?, closed}` (emits `stage`); the six type components take D7's props.
  - `PageView` keeps a blank `Staged` per page and draws Submit with the type's label, disabled when closed, with no handler yet: group 7 replaces the blank with `fresh`/`loadStaged` and wires Submit.
- **Settled in implementation (12/3/2026), staged keys.** `values`: `q:<id>` → option id, `a:<id>` → choice. `other`: `q:<id>` → text; the key's presence means Other is picked (empty text included), and picking an option removes it. `notes`: `page` (the options note, the plan note), `a:<id>`, `d:<id>`. `verdicts`: `page` → `approve` or `changes` (plan), `d:<id>` → `approve`, `change` or `skip`. `drafts`: `d:<id>` → `{text, base}`, created on the first keystroke in the draft's text box and removed by Reset to Agent Text.
- **Settled in review (12/3/2026), links.** `safeHref` accepts only `http://`, `https://` (any case) and `mailto:`: `http:/api/pair` or `http:foo` would be a link on this site. The sink scan also refuses `srcdoc`, `setHTMLUnsafe`, `parseHTMLUnsafe`, `createContextualFragment` and `parseFromString`, and any `href` or `src` outside `text/SafeLink.ts` and `text/Markdown.ts` (a component may pass `:href` to `SafeLink`). Those two are matched by their path under `web/src`, so a file of the same name elsewhere is not exempt (branch review, 12/3/2026).
- **Settled in review (12/3/2026), work board, as the it-pages kit draws it (lead decision).** Done when the trimmed `stage` is Done, Closed, Merged and Closed, or Abandoned (any case), folded under "Done in the Last N Days (n)" for `doneDays` after `updated` and hidden when empty; otherwise Waiting on You when `waitingOn` is "you" (any case), else In Progress. Headings carry counts, "Waiting on You (n)" and "In Progress (n)", with "Nothing needs you right now." and "Nothing in progress." when empty. Stale: not done and `updated` more than `staleHours` ago. An unreadable `updated` counts as the epoch (Stale, never Done). Newest first. "Waiting on …" is shown only when it isn't you.
- **Settled in review (12/3/2026), drafts, as the kit draws them.** Any questions come first, with no heading. An editable plain draft shows its text box at once; an editable Markdown draft opens rendered, with an Edit Text / Show Rendered toggle kept as this tab's view state, never staged; Reset to Agent Text is shown on every editable draft. The Change note ("What should change? I’ll redraft it and ask again.") shows only once Change is picked. The counter and the limit count UTF-16 code units (`draftLength`, the kit's count), so group 7's over-limit check uses `draftLength` too. Group 7 computes a draft's `edited` as its staged text ≠ the agent text.
- **Settled in review (12/3/2026), wording and tones, from the kit.** "Your Verdict" above the plan verdict, plan note placeholder "What should change (optional when approving)", Other placeholder "What should it be instead?", empty decisions "Nothing to decide right now." Result outcome tags are coloured `ok` (pass, passed, done, applied, approved, posted, merged, created, closed, ok), `bad` (fail, failed, error, rejected, blocked, not applied, not posted) or `warn` (skipped, deferred, held, pending, waiting, undecided), matched trimmed and in any case; other words stay plain. Times show am/pm.
- **Settled in implementation (12/3/2026), Markdown.** Headings keep their depth; table alignment is a class (`align-left`, `align-center`, `align-right`), not a style; link-reference definitions draw nothing; a task checkbox shows inline as its source text (`[x] `); if the lexer throws, the field shows as typed.
- **Settled in implementation (12/3/2026), tests.** The e2e tests read M1's fixtures in place. The harness adds `publish(svc, id, type, title, data?, state?)` (state through `--state`), `patchState(svc, id, patch)` (`agent-office state`), `fixture(name)` and `publishFixture(svc, id, fixture, title?)`. `each_page_type_renders_from_fixture` fixes the page's clock at 12/3/2026 so the work fixture's Stale and Done hold.

### D8. Staging, Submit and Version Safety (Task Group 7)

**Interfaces:**
- Consumes: D6, D7.
- Produces:

```ts
// answer/staged.ts
// declared in answer/types.ts (group 6)
export interface Staged { version: number; prints: Record<string, string>;   // item key -> fingerprint of the item as shown
  values: Record<string, string>; other: Record<string, string>; notes: Record<string, string>;
  verdicts: Record<string, string>; drafts: Record<string, { text: string; base: string }> }   // base: the agent text the edit started from
export function fresh(data: PageData, version: number): Staged
export function loadStaged(pageId: string): Staged | undefined
export function saveStaged(pageId: string, s: Staged): void      // localStorage key ao:staged:<page id> (D1)
export function clearStaged(pageId: string): void
// answer/carry.ts
export function carryOver(s: Staged, to: PageData, toVersion: number): { staged: Staged; marks: Marks; earlierEdits: Record<string, string> }
// answer/payloads.ts
export function buildAnswer(type: PageType, data: PageData, s: Staged): { ok: true; payload: unknown } | { ok: false; problem: string }
// answer/outbox.ts
export interface OutItem { clientId: string; pageId: string; body: SubmitBody; state: 'sending' | 'waiting' | 'failed'; code?: string }
export function send(item: Omit<OutItem, 'state'>): Promise<{ id: string } | ApiError>
export function useOutbox(pageId: string): OutItem[]
```

**Rules:**
- **Items and identity.** Items are questions (options, plan, draft), asks (decisions), drafts (draft) and plan sections, keyed `q:<id>`, `a:<id>`, `d:<id>` and `s:<index>`. Each item's fingerprint is FNV-1a (32-bit, hex) of its JSON with keys sorted. Against the fingerprints in `Staged`, an item is `new` if its key is absent and `changed` if its fingerprint differs; after a carry-over the fingerprints become the new version's. This needs no copy of the old version's data, so it works the same after a reload.
- **Carry-over.** A pick carries over when its item id and the chosen option id (or decision choice) exist in the new version and the item is not `changed`; a pick on a `changed` item is cleared (plan page, 12/3/2026). A draft whose agent `text` changed always loses its verdict, edited or not. A draft's edited text carries over only if the new agent `text` equals the edit's `base`; otherwise the edit goes into `earlierEdits`, shown as "Your edit to the previous version" with a Restore button.
- **Payloads** are exactly M1's (`answers`, `other`, `note`, `decisions`, `verdict`, `drafts{verdict, edited, text?, note?}`), with `note` left out where `allowNote` is false. A question answered Other goes only in `other` (its text), never in `answers`, because M1 refuses an option id that isn't listed. Checks before sending mirror M1 and the kit: every required question answered, Other text non-empty, every ask decided unless `allowPartial` (then at least one), a verdict and, for Request Changes, a note; for drafts, every draft decided, a note on Change, and no Approve over `limit`. A draft's `edited` is true when its staged text differs from the agent text, and its length against `limit` is `draftLength` (UTF-16 code units, as the kit counts; settled in review, 12/3/2026).
- **Submit gating.** Submit is disabled while `page.version < newestVersion`, while the page is closed, and while any `answer`-kind outbox item for this page is `sending` or `waiting`, so a second press during an outage can't store a second answer with a new client id.
- **Race banner.** If `newestVersion` grows while a submit is in flight and the submit then succeeds: banner "Your answer was saved for version N; version M has just arrived."
- **Stale refusal.** On 409 `stale_version`: read the page, carry staged choices over, and show the banner "The page changed before your answer was saved. Review the marked changes and submit again." Nothing was stored.
- **Outbox.** Network errors and 5xx keep the item, shown "Not sent yet", retried with the same body and client id per Global Constraints; success or any 4xx ends it. In memory only (roadmap), one outbox per tab.
- **Kept staged work.** `saveStaged` on every change; restored on load through `carryOver` when the saved version is older than the one read; cleared on a successful submit, on `closed`, or on a 404 for the page (D1).
- **Settled in implementation (12/3/2026), carry-over.** A fingerprint is FNV-1a over the UTF-8 bytes of the item as `pages/defaults.ts` reads it (defaults applied, absent fields left out). A draft verdict is a pick: any change to the draft item clears it, not only a change of its text. The plan verdict (`page`) is a pick on the whole plan: any new, changed or removed section, question or header clears it, a change to the summary alone included (settled in review, below). Notes (`page`, `a:`, `d:`) are your own words and carry while their item exists, changed or not. An edit whose text equals its `base` (typed back to the agent's text) is no edit: dropped, never an earlier edit, and `edited` is false. An edit equal to the new agent text, or of a draft that is gone, is dropped, since there is nothing to restore. Earlier edits live in the view's memory, not in `Staged`, so a reload loses them; Restore stages the edit against the new agent text.
- **Settled in implementation (12/3/2026), payloads.** Other text and notes are sent trimmed, and left out when blank; `other` is left out when empty, as is a draft page's `answers`; a draft's `text` is sent only when edited, and its `note` only with Change. Checks run in the kit's order (questions, then verdicts, then notes, then limits) with the kit's wording, and the 32 KiB data limit is checked before sending (UTF-8 bytes of the JSON).
- **Settled in implementation (12/3/2026), interfaces.** `answer/types.ts` adds `PageData` (`OptionsData | DecisionsData | PlanData | DraftData`); `pages/defaults.ts` adds `answerData(type, raw)`. `outbox.ts` exports `SubmitBody` and `createOutbox(request)` (the module's `send`, `useOutbox`, `retryNow` and `forget` are `createOutbox(api)`'s); `useOutbox` takes a page id or a ref/getter and returns a `ComputedRef<OutItem[]>`. `send` resolves once, on success or a 4xx; an item is `sending` on its first try and `waiting` from its first failure until it ends; a `failed` item stays listed until `forget(clientId)`. `live.ts` adds `onStreamOpen(fn)`, and `main.ts` calls `onStreamOpen(retryNow)`. `Draft.vue` takes an optional `earlierEdits` prop and emits `restored` with the draft key.
- **Settled in implementation (12/3/2026), page view.** Staged work is saved only while something is staged (otherwise the key is removed), and restored through `carryOver` whenever the saved version differs from the one read. A success shows "Your answer was saved." (or the race banner) and clears staged work, in the race case too, since the carried-over picks were what was sent; a 4xx other than `stale_version` shows "Your answer wasn't saved (<code>)." The page view forgets its answer items once it has handled their result. The e2e harness adds `halt(svc)` (stop, keeping the home); `restart` on a halted service just starts it. `closed_page_disables_submit` also checks the staged key is removed on close, since group 6 already disabled Submit on a closed page.
- **Settled in review (12/3/2026).**
  - A draft the agent makes non-editable is reviewed as the agent wrote it: the payload uses its agent text (`edited` false) whatever was staged, and carry-over drops the edit rather than keep or offer it back.
  - An answer's reply is dealt with by whichever view shows its page when the reply comes. `outbox.ts` adds `whenSettled(clientId)` (the item's result while it is listed); a page view follows every answer item for its page when it opens, so leaving and coming back while an answer waits still clears staged work and shows the saved or stale banner. A success clears the page's stored staged work even when no view shows it.
  - While an answer for the page is being sent or waits, the choices are read-only (the type components get `closed` true), since an edit then would never be sent.
  - Marks merge across versions like earlier edits: older marks stay while their item exists, and the new version's marks are applied on top.
  - The over-limit message formats the limit with `toLocaleString()`.
  - Two tabs on one page each have their own outbox. Since branch review (12/3/2026), Submit keeps its client id in the staged record (`sending`), so a tab that submits the same work for the same version (compared key-sorted, bookkeeping left out) sends that id and the service's dedupe stores one answer. Any change to the staged work drops the id; a refusal lets it go; a success clears the record. A tab hears another tab's Submit through `storage` events on `ao:staged:<id>`: it shows that work with the note "Submitted in another tab", and starts afresh when the record is removed. The note never disables Submit or the choices, since the sending tab may close before its reply and no event would ever clear it (confirmation pass, 12/3/2026); a Submit here of the same work reuses the id. The note goes when the version shown changes, this tab submits, or you change the staged work here: that is your own work then, so the other tab's save neither wipes it nor removes it from storage (second confirmation pass, 12/3/2026). Only such an edit is written back after another tab's clear, and only once (a later clear stands); a tab you haven't touched leaves a clear made elsewhere in place (third confirmation pass, 12/3/2026). Work taken from a `storage` event is not written back, so a clear that races in stays cleared. A tab opened after another tab's Submit gets no note, but its own Submit of the same work reuses the id.
  - A plan's header is an item, `p:summary`: the page's title with the data's `item` and `summary` (branch review, 12/3/2026: an approval must not carry over text the person hasn't seen). A change to it marks the header Changed (`PageHeader` shows the tag) and clears a staged plan verdict like any other change; the note `page` still carries. Staged work saved before the header had a print has no `p:summary`: the next version marks the header Changed, not New, since a plan always had one (confirmation pass, 12/3/2026), and the verdict is cleared. On other page types the header has no print, since no pick covers the whole page.
  - `outbox_retries_with_same_client_id` runs the page on Playwright's clock with time paused, so only the stream's reconnect (250 ms) can resend before the outbox's own 1 s retry: it fails without `onStreamOpen(retryNow)`.

### D9. Messages, Answer Status and Waiting on You (Task Group 8)

**Interfaces:**
- Consumes: D6–D8.
- Produces: `AnswerList.vue` (props `{answers}`), `MessageBox.vue` (props `{page}`), `Waiting.vue`.

**Rules:**
- Status words: Held, Delivering (Claimed), Taken, Set Aside (with its reason). Each row shows kind (Answer, Message, Comment), version, time made (m/d/yyyy h:mm), and "by you" or "by agent".
- `MessageBox`: a textarea with a live count against 4,000 characters, sent through the outbox as `{kind: "message", version: <on screen>, client_id, data: {text}}`; works on closed pages and every type.
- The Waiting view lists `waiting` pages with title, type and link; the header count is `waiting.length`.
- **Settled in implementation (12/3/2026).**
  - `answer/status.ts` holds the words: `statusWord`, `kindWord`, `madeBy` and `sentText` (a message's or comment's text). Claimed reads "Delivering"; Set Aside reads "Set Aside: <reason>", or "Set Aside" when the reason is blank. Status tags reuse the result tones: Held and Delivering `warn`, Taken `ok`, Set Aside `bad`.
  - `AnswerList` is a section named "Answers and Messages", hidden while empty, oldest first by `made_ms`. A row reads kind, "Version N · m/d/yyyy h:mm am · by you" and the status; a message's or comment's text is drawn as text under it.
  - `MessageBox` ("Message the Agent") sends the text trimmed; the live count and the 4,000 limit apply to the trimmed text in scalar values, so the textarea has no `maxlength` (which counts UTF-16 units). Blank text can't be sent. The box empties on Send, and the message's outbox item is listed under it as "Sending…", "Not sent yet" or "Not sent (<code>)", a refused one with Dismiss (`forget`). Sending is never version-gated and never waits on a pending answer: M1 takes a message for any version that still exists. It shows only `message`-kind outbox items.
  - Both sit at the end of `PageView`, after Submit, on every page type. Neither uses `role="status"`, since group 7's banner is the only status inside `main`.
  - `Waiting.vue` and the header count needed no change: group 5 built them to D9, so `waiting_on_you_updates_live` passed when first written.

### D10. Reports and Comments (Task Group 9)

**Interfaces:**
- Consumes: D4 (`report_html`), D6, D8 (outbox).
- Produces:

```ts
// report/sanitize.ts
export function sanitizeReport(html: string): DocumentFragment
// report/anchor.ts
export function anchorOf(root: ShadowRoot, range: StaticRange): { start: number; end: number; quote: string }
export function rangeOf(root: ShadowRoot, start: number, end: number): Range | null
// report/ReportView.vue: props { page: PageWithAnswers }; creates the shadow root in onMounted and refills it when report_html changes
```

**Rules:**
- **DOMPurify config:** `RETURN_DOM_FRAGMENT: true`, `ALLOWED_TAGS`: `p br hr h1 h2 h3 h4 h5 h6 ul ol li blockquote pre code em strong b i u s del ins sub sup a table thead tbody tfoot tr th td caption dl dt dd details summary kbd mark small span div img`; `ALLOWED_ATTR`: `href title alt colspan rowspan start` (no `src`, so an `img` that survives has nothing to load); `ALLOW_DATA_ATTR: false`; `ALLOW_ARIA_ATTR: false`. After `sanitize` returns, each `img` in the returned inert fragment is replaced by a text node of its alt text (no change to the tree while DOMPurify walks it). An `afterSanitizeAttributes` hook keeps an `a`'s `href` only if `safeHref` accepts it, it is absolute (it starts with `http://`, `https://` or `mailto:`), and it is external: for http and https, `new URL(href).origin` is not `location.origin` and the host is not `127.0.0.1`, `localhost`, `[::1]` or a name ending in `.localhost` (the design keeps only external links, so a report can't point at the pairing route or the API). It then sets `target="_blank"` and `rel="noopener noreferrer"`; otherwise it removes the `href`. DOMPurify uses its own `dompurify` Trusted Types policy.
- The fragment goes into a shadow root (`mode: "open"`) on a plain host element, after a `<link rel="stylesheet">` to the report stylesheet built by Vite (`report.css?url`). The site's stylesheet does not reach inside.
- **Anchors.** Offsets count UTF-16 code units over the shadow root's text nodes in document order (`TreeWalker`, text nodes only). `anchorOf` reads `getSelection().getComposedRanges({ shadowRoots: [root] })`; a selection outside the report offers nothing. The quote is the range's text; over 500 characters the UI says so and sends nothing.
- **Highlights.** Comments for the version shown are drawn with `CSS.highlights` (one `Highlight` named `ao-comment`) from `rangeOf`; comments on older versions are listed as "on version N" without a highlight.
- **Report state.** `status` and `closed` from the report's state are shown; a closed report keeps comments enabled (Comment is a kind M1 accepts on any version that still exists).
- **Settled in implementation (12/3/2026), blocked `<base>` (lead decision).** DOMPurify's inert parse document inherits the page's CSP, so a report's `<base href>` is blocked there by `base-uri 'none'`: Chrome logs it and fires a `base-uri` violation on the page (twice: set, then removed). The page is unaffected: `document.baseURI` is unchanged and the element is gone from the fragment. `report_with_script_onerror_and_javascript_link_runs_nothing` keeps `<base>` in its input and allows only that directive (that console line and `base-uri` violation events, at most two each), checked on the hostile page itself; any other violation, console error, dialog or the `window.__pwned` canary fails it. The CSP stays exact and DOMPurify stays the only parser.
- **Settled in implementation (12/3/2026), report stylesheet.** The report stylesheet is a constructed sheet in the shadow root's `adoptedStyleSheets` (`report.css?inline` through `CSSStyleSheet.replaceSync`, built once and shared), not a `<link>` to `report.css?url`. A constructed sheet is CSSOM, like `el.style`, so `style-src 'self'` does not apply and the CSP needs no change (the e2e tests see no violation and see the styles apply inside the report only); it also needs no request and no `<style>` element, and `ReportView.vue` sets no link attribute, so it needs no sink-scan exception.
- **Settled in implementation (12/3/2026), interfaces.** Beyond the signatures above: `anchorOf` takes any `AbstractRange` (a `StaticRange` from `getComposedRanges`, or a `Range`) and returns `null` when either end is outside the shadow root. `anchor.ts` also exports the `Anchor` type, `QUOTE_LIMIT` (500) and `quoteFits` (scalar values), `locate(root, anchor)` (the range at the offsets when the text there is the quote, else the quote's occurrence nearest `start`, else `null`; highlights use it, since the quote is the anchor) and `readAnchor` (an anchor from the wire). `answer/status.ts` adds `commentQuote` and `outboxWord` ("Sending…", "Not sent yet", "Not sent (<code>)", now shared with `MessageBox`). `AnswerList` takes an optional `version` (the one shown): a comment row shows its quote as text, and "on version N" when made on another version. `ReportView` shows a Comment button (sticky, under the report) while the selection is inside the report; over 500 characters it shows "Comments can quote at most 500 characters." instead. The comment form ("Comment on the Report") shows the quote and a 4,000-character box (trimmed, scalar values, blank can't be sent); the comment goes for the version it was selected on. Unsent and refused comments are listed under it with Dismiss (`forget`). `PageView` draws `ReportView` keyed by page id. No `role="status"`.
- **Settled in implementation (12/3/2026), loopback.** A report link to a loopback host loses its `href`: 127.0.0.0/8 (the URL parser turns `127.1` and `2130706433` into that form), `0.0.0.0`, `localhost` and any `.localhost` name (a trailing dot ignored), `[::1]`, `[::]`, and the IPv4-mapped and IPv4-compatible forms of 127.0.0.0/8 and 0.0.0.0 (`[::ffff:7fxx:xxxx]`, `[::7fxx:xxxx]`, `[::ffff:0:0]`). An `href` on any element other than `a` is removed (settled in review, 12/3/2026).
- **Settled in implementation (12/3/2026), sink scan.** `report/sanitize.ts` is the scan's one narrow exception besides `SafeLink.ts` and `Markdown.ts`: exactly three uses of `href` are allowed there (the allow-list entry, `a.getAttribute('href')` and `a.removeAttribute('href')`), each exactly once; any other link or source use in it, or a second copy of an allowed one, still fails, and the scan's self-check proves that.

### D11. Acceptance and Docs (Task Group 10)

- One Playwright run covers every roadmap acceptance item (see `tasks.md` 10).
- `README.md` gains build and run steps (UI build, then Cargo; `agent-office open`).
- `docs/roadmap.md`: only the M2 row and the M2 section change.

## Assumptions

- Chrome on this Mac supports `Selection.getComposedRanges`, the CSS Custom Highlight API, Trusted Types and fetch streaming (all in Chromium since 2025); Playwright's bundled Chromium is current enough.
- The default port 4790 stays free; agents and M3's skill will link pages as `http://127.0.0.1:4790/pages/<id>`.
- pnpm (installed with Homebrew) and network access for `pnpm install` are available on the owner's Mac for the UI build.
- Vue's runtime creates its `vue` policy at load (round 2, 12/3/2026); with `hoistStatic: false` and no `v-html` it never passes our templates or agent data through it. The CSP tests confirm no violation at load.
- `packageManager` in `web/package.json` makes the Homebrew pnpm switch to the pinned version, which may download it on the first install.

## Risks / Trade-offs

- [A sanitiser bypass runs with the site's authority] → strict CSP with Trusted Types limited to the `dompurify` and `vue` policies is the second layer; the hostile-report test runs in a real browser (Review Focus 1).
- [Any site can send requests to loopback] → Host, Origin and custom-header checks before any route; SameSite=Strict cookie on `/api`; refusals logged at debug only (Review Focus 2).
- [The cookie is shared by every port on 127.0.0.1] → `Path=/api` and SameSite=Strict narrow it; a local process running as you is outside the threat model (design, Security).
- [Another server on 127.0.0.1 sets its own `ao_session` with a longer path, which the browser sends first, and locks you out] → the cookie check tries up to four well-shaped `ao_session` values and goes on with the first valid one; the cap bounds the store reads per request (branch review, 12/3/2026).
- [`made_by_person` is only as strong as pairing] → an agent running as you can mint a pairing code over the owner-only socket, pair itself, and send answers marked person-made. A local process running as you is outside M2's threat model, but M4's unattended mode relies on the flag and must address this (branch review, 12/3/2026).
- [A per-request store call to check the cookie slows the UI under load] → one indexed read, and at most one write a minute per session.
- [Staged text in local storage] → readable only by your own account, cleared once sent (D1).
- [Vue binds URLs without filtering] → every `:href`/`:src` goes through `safeHref`; the hostile-data test covers links in every field.
- [Vue's pass-through `vue` policy is allowed by the CSP] → nothing of ours or the agent's reaches it: `v-html` banned and scanned for, `hoistStatic: false`, runtime-only build; DOMPurify stays the only HTML parser.
- [Two Markdown renderers] → pulldown-cmark for report bodies (then sanitised), the `marked` lexer for page fields (never HTML). They may differ slightly in edge cases; each is tested on its own path.

## Deferred

- Deleting or hiding pages from the UI (needs a store call and route; belongs with the M5 skill rewrite or its own change).
- A sign-out button and a list of paired browsers.
- Sorting the page list by last change (needs an `updated` time on summaries).
- Other browsers in the Playwright run.

## Migration Plan

No schema change. `agent-office service install` after a release build picks up the UI. Existing M1 pages show at once.

## Open Questions

None. The plan page's three questions were answered on 12/3/2026 (D1).

## Review Record

| Round | Reviewer Lane | Result | Changes Made |
|---|---|---|---|
| 1 | Fresh subagent: roadmap fidelity, spec/test coverage, M1 interfaces, security, feasibility | 6 material, 17 minor | M1's TCP tests updated for the Host guard and the shell; `session_idle_30_days_is_401` written; the cookie is re-sent when `last_seen_ms` is written (30 days from last use); one event stream per browser through a Web Lock leader and BroadcastChannel; report links to the site or loopback dropped; Submit disabled while an answer waits in the outbox. Minors: harness `restart`, group 6/7 type split, sink scan skips tests, tiers for groups 5 (T3) and 8 (T2), exact CSP, allow-list and Markdown fields inlined in the specs, `--print` debug-only, stream stops on 401, page and answers in one store call with rendering off the store thread, M1-check wording, race-banner test, images replaced after sanitising, Other answers only in `other`, a changed draft always loses its verdict, exact versions, one counting rule. |
| 2 | Same reviewer: round-1 fixes plus the owner's Vue/pnpm revision | 1 material, 6 minor | All round-1 fixes confirmed. Vue's runtime creates a `vue` Trusted Types policy at load, so the CSP names `dompurify vue` up front (the owner-approved d3 fallback), keeping `hoistStatic: false` and the `v-html` ban. Minors: debug-only CLI tests marked `#[cfg(debug_assertions)]`; harness pairing wording; `vitest run` and `vue-tsc --noEmit` scripts; runtime-only Vue rule and `template:` in the sink scan; where an allowed install script goes (`web/pnpm-workspace.yaml`); `packageManager` download note. |
| 3 | Same reviewer: confirmation pass over round-2 fixes | 0 material, 0 minor | All round-2 fixes confirmed consistent across design, tasks and spec deltas; strict validate passes. No further material findings. |
| 4 | Branch review, T3: 6 parallel fresh reviewers (layers-and-lenses Full Layered Pass) at feecdd1, then 1 batched verifier | 1 material (confirmed, raised by 4 of 6), 9 minor | A plan's title, item and summary get a page-level print (`p:summary`), so a change clears a staged Approve and shows Changed. Minors: up to four `ao_session` cookies tried (no shadowing by another port); a failed read re-reads when a relevant change was buffered; tabs share an answer's client id through the staged record; sink-scan exemptions matched by path; Risks lines (person-made limits, cookie shadowing); README manual unpairing; proposal notes the M1 dedupe change; PR text fixed (default browser, Changes to M1, archive link). |
| 5 | Fresh confirmation reviewer over feecdd1..3b46b20 | 1 material, 3 minor | Another tab's pending answer no longer locks Submit (a tab that closed mid-send locked the other until reload): it is a note, and Submit reuses the shared id. Minors: no write-back of storage-sourced work; old stored work marks the header Changed; cap boundary test at four decoys. |
| 6 | Fresh confirmation reviewer over 3b46b20..41c0e6c | 1 material, 1 minor | An edit made while the note shows clears the note and survives the other tab's save, on screen and in storage. The note reads "Submitted in another tab". |
| 7 | Fresh confirmation reviewer over 41c0e6c..9df13e5 | 0 material, 2 minor | Write-back after another tab's clear only for an edit made during its note, once; stale comment reworded (aa87815, 82fe50c, diff read by the lead). No further material findings. |
