# Proposal: Add Browser UI (M2)

## Why

M1 holds pages and answers, but the only way to answer today is the `agent-office answer` test command, and its answers are never person-made. M2 is the part you actually use: a browser UI on this Mac that shows each page an agent publishes, lets you answer it, and keeps up in real time, so answers reach the asking session tied to the version you saw.

**Goal:** answer every page type in a browser, paired to this Mac, under a strict CSP, with live updates and nothing an agent writes able to run as script.

## What Changes

- **Pairing.** `agent-office open [<page>]` asks the service for a one-use code and opens the UI with it in the URL fragment; the UI trades it for an `ao_session` cookie (HttpOnly, SameSite=Strict, `Path=/api`), stored only as a hash. Host and Origin are checked on every TCP request, and every `/api` request carries `X-Agent-Office: 1`.
- **App shell.** A Vue 3 + Vite + TypeScript app in `web/` (built with pnpm), built to `web/dist/` and embedded in the binary, served on the existing loopback port with a strict CSP (scripts, styles and images from the site only; no inline or eval; Trusted Types enforced).
- **Browser API on TCP.** List pages with Waiting on You, read a page with its answers, submit person-made answers and messages and comments, and an SSE `/api/events` stream, all behind the cookie.
- **Real-time.** Subscribe-then-snapshot catch-up; a new version appears at once, staged choices carry over by item id, changes are highlighted, Submit waits for the current version, and a stale refusal reloads with choices kept. Unsent submissions are retried with the same client id.
- **Page types.** Options, decisions, plan, draft, checks and work drawn from M1's shapes with the it-pages defaults; agent strings as text, Markdown fields drawn as elements, links limited to http, https and mailto.
- **Reports and comments.** Markdown reports rendered by the service with pulldown-cmark; all report HTML sanitised in the browser with DOMPurify into a shadow root with its own stylesheet; comments anchored to selected text.
- **Messages and Waiting on You.** A message box on every page, each answer's delivery status, and a Waiting on You view.

## Capabilities

### New Capabilities

- `browser-access`: pairing codes, browser sessions and their cookie, Host/Origin/header checks, the CSP and other response headers, and serving the embedded app shell.
- `browser-api`: the cookie-protected `/api` routes on loopback TCP (pages, page with answers, submit, events) and how they map M1's store and errors.
- `browser-ui`: what the UI shows and does: page types, rendering rules, real-time catch-up, staging and carry-over, submit gating, the outbox, reports and comments, messages, answer status and Waiting on You.

### Modified Capabilities

- `agent-socket-api`: the socket gains `POST /pair-codes`; loopback TCP now serves the UI and `/api` as well as `/healthz`.
- `cli`: a new `open` command.
- `answers`: a comment anchor's offsets count UTF-16 code units in the report's text as drawn, and are hints; `quote` is the anchor.

## Impact

- **New code:** `web/` (Vue app, Vitest unit tests, Playwright end-to-end tests); `crates/ao-core/src/browser.rs`; `crates/agent-office/src/service/{browser_api.rs,browser_auth.rs,shell.rs}`; `crates/agent-office/build.rs`; `crates/agent-office/src/cli/open.rs`.
- **Changed code:** `crates/agent-office/src/service/{mod.rs,agent_api.rs}` (TCP router, pair-code route, prune), `crates/agent-office/src/cli/mod.rs`, `crates/ao-core/src/answers.rs` (M1's client-id dedupe now also matches who made the answer, so a socket submit is never handed a person-made answer's id, or the reverse), and M1's tests `crates/agent-office/tests/common/mod.rs` (TCP requests send `Host: 127.0.0.1:<port>`) and `crates/agent-office/tests/service.rs` (`port_zero_writes_actual_port` now expects the shell on GET).
- **Dependencies:** Rust: `include_dir`, `sha2`, `base64`, `pulldown-cmark`. Web (pnpm, Node 24): `vue`, `vue-router`, `vite`, `@vitejs/plugin-vue`, `typescript`, `vue-tsc`, `dompurify`, `marked` (lexer only), `ulid`, `vitest`, `jsdom`, `@vue/test-utils`, `@playwright/test` (Chromium).
- **Schema:** none; M1 already created `browser_sessions` and `pair_codes`.
- **Build:** a release build needs `web/dist/` built first (D1).
- **Unblocks:** M4 (its unattended switch lives in this UI) and M3's skill, which can link pages as `http://127.0.0.1:4790/pages/<id>`.
