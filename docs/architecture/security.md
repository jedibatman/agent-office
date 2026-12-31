# Security

This page covers the guards in today's build: what the Office Service protects and from whom, how the Agent Client and the Owner UI get in on the Agent Channel and the Owner Channel, how Owner Access pairs a browser and the status menu, how agent text is kept from running in the Owner UI, how a self-update checks what it installs, and what logs hold. The rules these guards keep are in [concepts](concepts.md#rules-that-hold-everywhere). The rest of the page is as built, on today's bindings.

## Threat Model

The things to protect are the owner's attention and intent: an answer must act only on what the owner saw, once, and nothing should run unattended or write elsewhere without the owner's say. The anti-goals in the [overview](README.md#non-goals-and-anti-goals) state this as failure cases.

In scope:

- **Stale or doubled answers.** Version checks and client-id dedupe at submit, and fenced claims at delivery ([answers.rs](../../crates/ao-core/src/answers.rs); see [flows.md](flows.md)).
- **Other users on the machine.** The Private Home and every file the service creates are owner-only, and the Agent Channel checks which user is calling (today the home is 0700 and the socket checks the peer's user id with `getpeereid`: [service/mod.rs](../../crates/agent-office/src/service/mod.rs), [auth.rs](../../crates/agent-office/src/service/auth.rs)).
- **Web pages in the owner's browser.** Any site can send requests to loopback. The TCP guard, the custom header, `SameSite=Strict` and the CSP stop them reading or changing anything.
- **Hostile page content.** Page data, titles and reports come from agents and may carry markup or script meant to run in the UI.
- **A tampered or substituted release.** A self-update downloads code and runs it. The feed, the network or a cache could offer a release the project never published, or an old one.

Out of scope: an agent or other process running as the owner. It can already read the owner's files and run the owner's tools; it can read the Agent Channel secret (`socket-token`), call the Agent Channel, and resume sessions itself. The unattended switch, the Install Automatically switch, Keep Questions on Pages and the note a run receives are guards against accidents, not enforcement ([runner.rs](../../crates/agent-office/src/service/runner.rs)). Agents are trusted; the guards are against accidents, other users and other web sites ([rule 13](concepts.md#rules-that-hold-everywhere)).

## Socket Auth

Every Agent Channel request must pass two checks: the caller is the same user as the service, as the channel itself reports, and the request carries the current secret, compared in constant time. The secret is new on every start, kept in an owner-only file, and never put on a command line ([rule 9](concepts.md#rules-that-hold-everywhere)).

### Today's Binding

`require_owner` runs on every socket route, the fallback included ([auth.rs](../../crates/agent-office/src/service/auth.rs)):

- The peer's user id, read with `getpeereid` when the connection is accepted, must equal the service's own. A failed read is never let in.
- The `X-Agent-Office-Token` header must equal the token the service wrote to `<home>/socket-token` at this start, compared in constant time.

Anything else gets `401 unauthorized`. The token is 32 random bytes as hex, written mode 0600 through a temp file and rename ([paths.rs](../../crates/agent-office/src/paths.rs)). Clients read it afresh for every request and retry once on a 401, since the service may have restarted in between ([client.rs](../../crates/agent-office/src/cli/client.rs)). The token never goes on a command line. Requirements: [agent-socket-api spec](../../openspec/specs/agent-socket-api/spec.md).

## Images

An agent's image is bytes from outside, so nothing the sender says about it is trusted: its type and size are read from the bytes themselves, and anything over the limits is refused before it is stored. The Owner UI reads an image only through a page that uses it.

### Today's Binding

`POST /assets` is on the socket only, behind both checks above; loopback TCP answers it 404. It takes the raw bytes of one image and checks them in this order (`upload_asset` in [agent_api.rs](../../crates/agent-office/src/service/agent_api.rs), `sniff` in [assets.rs](../../crates/ao-core/src/assets.rs)):

- **Size:** at most 2 MiB, enforced while the body is read, so a larger one is never held in memory whole. Otherwise `413 too_large: asset`. The other socket routes keep their 4 MiB limit.
- **Type:** PNG, JPEG or WebP by the signature in the bytes. The request's `Content-Type` is ignored. An empty body, another type, or a header that can't be read is `422 invalid_data: body`.
- **Sides:** read from the header, with every read bounds-checked; the pixels are never decoded. A side of 0 is `422 invalid_data: body`, and one over 4,096 pixels is `413 too_large: asset_pixels`.

A refused image never reaches the store thread. `agent-office asset add` applies the 2 MiB limit itself before sending, stops reading a file or stdin one byte past it, and never sends the file's name ([cli/asset.rs](../../crates/agent-office/src/cli/asset.rs)). Logs hold the route, the image's id and the error code ([What Logs Hold](#what-logs-hold)).

`GET /api/pages/{id}/assets/{asset}` gives a paired browser an image's bytes, behind the [guard](#tcp-host-origin-and-header-guard) and the cookie check like every `/api` route (`get_asset` in [browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), `page_asset` in [assets.rs](../../crates/ao-core/src/assets.rs)). A plain image element can't send `X-Agent-Office: 1`, so it gets `403 forbidden`.

- **Scope:** only an image that a kept version of that page uses. No route serves an image by its id alone. A page that doesn't exist, an image that doesn't exist, and one the page doesn't use (another page's, or only a pruned version's) all get the same `404 not_found`, so a page can't be used to find out what others hold. An `asset` that isn't 64 lowercase hexadecimal characters is `422 invalid_data: asset`, checked before the store is read.
- **Headers:** `Content-Type` is exactly the type found at upload, `Cross-Origin-Resource-Policy: same-origin` keeps other sites from loading it, and the [headers on every reply](#csp-and-headers) add `nosniff`, the CSP and `no-store`, so the browser's disk cache keeps no copy of a deleted page's images.
- **Logs:** a refusal's line holds the route, page id, image id and code. A malformed image id is left out, since it could be any text.

## TCP Host, Origin and Header Guard

`guard` runs on every TCP request before any route ([browser_auth.rs](../../crates/agent-office/src/service/browser_auth.rs)):

- **Host:** exactly one `Host` header equal to `127.0.0.1:<port>`, and an absolute-form request target must match too. Otherwise `421 bad_host`. This defeats DNS rebinding: a page on another name that resolves to loopback still sends its own name.
- **Origin:** if present, exactly one, equal to `http://127.0.0.1:<port>`.
- **`/api`:** every request carries `X-Agent-Office: 1`, and anything other than `GET` must carry an `Origin`. A cross-site page can't add a custom header without a CORS preflight, which the service never approves.

A refusal is `403 forbidden`. Refusals and unknown TCP routes are logged at debug level only, so outside noise can't grow the log. The TCP request body limit is 64 KiB. Requirements: [browser-access spec](../../openspec/specs/browser-access/spec.md).

## Pairing and the Session Cookie

Pairing is how a browser gets in; it works like a hotel key card cut at the front desk and handed over in person.

1. `agent-office open [<page-id>]` asks the socket for a pairing code (`POST /pair-codes`). The code is 32 random bytes, base64url; only its SHA-256 is stored, and it expires in 10 minutes ([agent_api.rs](../../crates/agent-office/src/service/agent_api.rs), [browser.rs](../../crates/ao-core/src/browser.rs)).
2. It opens `http://127.0.0.1:<port>/[pages/<id>]#pair=<code>` by passing an AppleScript `open location` to `/usr/bin/osascript` on stdin, so the code is in no process listing, and it never prints the URL (only a debug-build `--print` does) ([cli/open.rs](../../crates/agent-office/src/cli/open.rs), [launcher.rs](../../crates/agent-office/src/launcher.rs)).
3. The fragment never reaches the server. The UI removes it from the address bar and history before any request, then posts the code to `POST /api/pair` ([main.ts](../../web/src/main.ts)).
4. `pair` spends the code (unused, unexpired, one transaction) and starts a browser session with a new 32-byte token, of which only the hash is stored. The reply sets `ao_session` with `HttpOnly; SameSite=Strict; Path=/api; Max-Age=2592000` (`pair`, `COOKIE_ATTRS` in [browser_auth.rs](../../crates/agent-office/src/service/browser_auth.rs)).

`require_browser` checks the cookie on every `/api` route except pairing. It tries up to 4 `ao_session` values, since another server on `127.0.0.1` may set its own cookie of that name (cookies aren't port-scoped). A session unused for 30 days is gone; when the check writes `last_seen_ms` (at most once a minute) the reply sets the cookie again, so the 30 days count from last use ([browser.rs](../../crates/ao-core/src/browser.rs)). A 401 from `/api` switches the UI to the Not Paired view, which says how to pair ([api.ts](../../web/src/api.ts), [App.vue](../../web/src/App.vue), [NotPaired.vue](../../web/src/views/NotPaired.vue)).

### The Status Menu's Native Path

The status menu is a native client of the Owner Channel, so it can't take a code in a URL fragment. It pairs in one process instead: the key card is cut and handed over inside the same room ([rule 10](concepts.md#rules-that-hold-everywhere); [OwnerClient.swift](../../macos/notifier/Sources/AgentOfficeKit/OwnerClient.swift), [SocketClient.swift](../../macos/notifier/Sources/AgentOfficeKit/SocketClient.swift)).

1. It asks for a code on the socket (`POST /pair-codes`), passing both socket checks like any Agent Channel client: same user, current `X-Agent-Office-Token`.
2. It posts the code to `POST /api/pair` at once and reads `ao_session` from the reply's `Set-Cookie` itself.
3. The code and the token live only in that process's memory: never in an argument, a URL, a file, the Keychain, a cookie store or a log. Its URL session is ephemeral, with no cookie storage, no cache and no stored credentials.
4. Every request carries the token in its own `Cookie` header, `X-Agent-Office: 1`, and `Origin: http://127.0.0.1:<port>` on anything but GET, so it passes the same [guard](#tcp-host-origin-and-header-guard) as the browser and can send nothing the browser couldn't.
5. The loopback port isn't owned: while the service is down another local user could listen on it. So after an unreachable service, a timeout or a closed stream, the menu asks `GET /ping` over the socket, in the owner-only home, and reads `service.json` again before it sends the token to that port.
6. A 401 pairs again once; a second drops the token, and only the event stream's reconnect pairs again, so a refusal can't loop.

Its session is an ordinary browser session in the store, ending after 30 days unused; the menu holds a new one after every launch.

## CSP and Headers

`headers` in [shell.rs](../../crates/agent-office/src/service/shell.rs) sets these on every TCP reply, refusals included:

- `Content-Security-Policy`: `default-src 'none'`; scripts, styles, images, fonts, connections and the manifest from `'self'` only; `script-src` also allows `'wasm-unsafe-eval'`, so the page can compile WebAssembly, which only the code highlighter's engine, bundled in our own script, does; `object-src`, `base-uri`, `form-action` and `frame-ancestors` all `'none'`; `require-trusted-types-for 'script'` with only the `dompurify` and `vue` policies allowed. No `unsafe-inline` or `unsafe-eval`: JavaScript `eval` and `new Function` stay refused.
- `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `X-Frame-Options: DENY`, `Cross-Origin-Opener-Policy: same-origin`.
- `Cache-Control: no-store`, except hashed assets, which are immutable for a year.

The build keeps the UI inside that policy: Vite never inlines assets as `data:` URIs, and Vue templates are never inserted as HTML strings ([vite.config.ts](../../web/vite.config.ts)).

## Agent Text and Reports

**Ordinary page data** is drawn as text through Vue. Markdown fields are split into tokens by `marked` and built as elements, so agent text only ever becomes text; raw HTML shows as literal text ([tokens.ts](../../web/src/text/tokens.ts)). A Markdown file in a diff shown Rendered is built the same way, from the same mapping ([RenderedDiff.ts](../../web/src/code/RenderedDiff.ts)). A code fence draws as a code view whose code and tokens are text nodes too, and a `diff` or `patch` fence as a diff view whose patch lines, paths and markers are text nodes as well; token colours are classes, named by a counter, in a stylesheet the UI builds, and only `#rrggbb` values from the themes reach it ([colours.ts](../../web/src/code/colours.ts)), never a `style` attribute. Every link from agent data must be absolute `http`, `https` or `mailto` (`safeHref` in [links.ts](../../web/src/text/links.ts)). A test fails if any UI file uses `v-html`, `innerHTML`, `eval` or a similar sink, or if a file outside a short allowed list sets a link or source attribute ([no-html-sinks.test.ts](../../web/src/no-html-sinks.test.ts)).

**Mock-up images** are drawn from bytes, never from a URL: the UI fetches them with the API header, decodes them with `createImageBitmap` and draws them on a canvas ([MockupCanvas.vue](../../web/src/mockups/MockupCanvas.vue)), so no image source is set, no object URL is made and `img-src` stays `'self'`. The browser's own decoder reads the file, one image at a time ([images.ts](../../web/src/mockups/images.ts)). The bytes stay in memory and are let go when you leave the page. An image's `alt`, its frames' labels and an image block's caption only ever become text or ARIA attributes. Previews fetch no image.

**Reports** are the one place agent HTML is drawn. The service renders Markdown reports to HTML with pulldown-cmark and passes HTML reports through unchanged; it sanitises nothing (`render_report` in [browser_api.rs](../../crates/agent-office/src/service/browser_api.rs)). The UI sanitises every report with DOMPurify (`sanitizeReport` in [sanitize.ts](../../web/src/report/sanitize.ts)):

- An allow-list of tags (text, lists, tables, code, `details`, `a`, `img` and a few more) and of attributes (`href`, `title`, `alt`, `colspan`, `rowspan`, `start`); no data or ARIA attributes. Script, style, forms, frames, SVG and the rest are dropped.
- A link survives only if it is absolute `http`, `https` or `mailto` and points off this site and off every loopback name, so a report can't link to the pairing route or the API. Kept links open in a new tab with `noopener noreferrer`.
- Every image is replaced by its alt text, so nothing loads.
- The result is a DOM fragment, never a string, drawn in a shadow root with the report's own stylesheet, so a report can't borrow the app's controls or styles ([ReportBody.vue](../../web/src/report/ReportBody.vue)).
- Chart blocks are recognised while DOMPurify walks the tree, not by an attribute, so agent markup can't mark a chart host of its own.
- So are code fences in Markdown reports (a `pre` whose `code` has one `language-<word>` class, or none): each becomes an empty host made by the UI, and its text is read from the sanitised tree, so a code or diff view draws only what DOMPurify kept, as text nodes. Its colours are classes in a stylesheet the UI builds, never `style` attributes. HTML reports mark nothing, so their code stays plain.

If the sanitiser were bypassed, injected script would still have to get past the CSP and Trusted Types.

## Updates

A self-update installs only what the project signed, and checks it before anything is replaced. The list of releases is a manifest signed with a key the project holds offline and in its release pipeline; its public half is built into every binary, and a manifest is read only after its signature verifies. The release itself must match the manifest, carry the project's code signature, and open a copy of the owner's database before it is swapped in. Nothing on the owner's machine holds a secret or signs in. Installing on its own needs the owner's yes in the Consent Prompt, as turning on unattended reopen does.

### Today's Binding

- **Signed manifest, checked before it is read.** Each check fetches `<channel>.json` and its `.minisig` and verifies the signature over the raw bytes with `minisign-verify`, against the Ed25519 keys in [update-keys.pub](../../macos/signing/update-keys.pub), embedded at build time; a key of any other algorithm is refused when the keys load. Only then is the manifest parsed, and its channel, version, tag, asset name, URL, SHA-256 and size must follow fixed rules ([update/manifest.rs](../../crates/agent-office/src/update/manifest.rs)). An old manifest replayed by a cache or an attacker can only hide an update: nothing at or below the installed version is ever offered.
- **Where the secret lives.** The secret key is a password-protected file kept off the repo, stored with its password as one item in the owner's 1Password, and the GitHub `release` environment's secrets `UPDATE_SIGNING_KEY` and `UPDATE_SIGNING_KEY_PASSWORD`. Only the `feed` job's signing step receives them; it verifies every new signature against the committed public keys before uploading. The minisign it signs with is a pinned release from its publisher, checked against a SHA-256 in the workflow before it is unpacked or run, not a package manager's current build. The environment admits only runs on `main` or a `v*` tag, so a pull request (one from a fork included) or a run on another branch can't read the secrets; a `v*` tag pushed on any commit, though, runs that commit's own workflow with them in reach, before the guard refuses a tag off `main`. Tag rulesets stop `v*` tags from being moved and stable `v*` tags from being deleted, with admin bypass; creating tags isn't restricted, since the workflow creates each prerelease's tag ([release.yml](../../.github/workflows/release.yml), [feed.sh](../../scripts/release/feed.sh)). The update key and the code-signing certificate share that one secrets store, so a leak of it defeats both checks; two keys still guard against a mistake in either alone. **Risk: write access is the trust line.** Anyone who can write to the repo can push to `main` or a tag, so their run reaches both secrets and can publish a signed release that installed builds accept; today only the owner has write access.
- **HTTPS only, no token.** The `reqwest` client uses rustls with the macOS trust store, allows HTTPS only (redirects included, at most 5), caps the manifest and signature at 64 KiB each and the archive at the manifest's `size`, and times out at 30 s and 120 s. It calls no GitHub API, and nothing on the Mac holds a token or runs `gh`. Stored and logged error details never carry a URL query ([update/http.rs](../../crates/agent-office/src/update/http.rs)).
- **The release must match.** The archive's SHA-256 must equal the manifest's. The `tar` listing must hold only files and folders under `agent-office-<version>/`, with no absolute or `..` path, before anything is unpacked; the unpacked tree must hold no link, no file with more than one hard link and nothing outside that one folder. The app's inner binary must pass `codesign --verify --strict` against `agent-office.req`, and the app itself against `notifier.req` (it keeps the notifier's id), both pinned to the committed certificate ([signing.rs](../../crates/agent-office/src/signing.rs)). When the home is on another volume, the copy staged in `~/Applications` is checked again before the swap, so the checked bytes are the installed bytes. The new binary runs only after that, in a scratch home, to report its version and run `service check` on a copy of the database ([update/install.rs](../../crates/agent-office/src/update/install.rs)).
- **The owner's confirm in front of automatic installs.** Setting the mode to `auto` from any other mode shows the same native dialog as unattended reopen, with its own message, on both the agent route (`POST /updates/mode`) and the browser route (`POST /api/updates/settings`, which the status menu uses); only its exact Turn On result stores `auto`. The agent route `/updates/settings` refuses a `mode` field outright. `off` and `notify` need no confirm, so a same-user process can turn updates down unasked; only the direction that lets code be replaced unattended is guarded. The guarantee holds at the API only, as with unattended reopen: a same-user process can still write the database file directly, and one with Accessibility rights can press the dialog's Turn On itself ([agent_api.rs](../../crates/agent-office/src/service/agent_api.rs), [browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), [dialog.rs](../../crates/agent-office/src/service/dialog.rs)).
- **Test hooks.** The test key (`AGENT_OFFICE_TEST_UPDATE_PUBKEY`), the local feed (`AGENT_OFFICE_TEST_FEED_URL`, which alone allows plain HTTP) and the `codesign` and `launchctl` stand-ins are read only under test hooks, which release builds never have. Under test hooks, an unset feed, `codesign` or `launchctl` stand-in fails closed without reaching the real one, and so does the dialog: with `AGENT_OFFICE_OSASCRIPT` unset, a confirm declines without running anything ([update/config.rs](../../crates/agent-office/src/update/config.rs), [dialog.rs](../../crates/agent-office/src/service/dialog.rs)).

## Other Guards

A few more guards keep the [rules](concepts.md#rules-that-hold-everywhere) in force. A session id must be safe to pass as one program argument. Every child process gets its arguments one by one, with no shell between, since some are agent-written text. Only the owner's yes in the Consent Prompt, outside the browser, turns unattended reopen or automatic installs on, whichever face of the Owner UI asks. Test routes never exist in a release build. Where the platform's Release Packaging allows it, releases are signed and checked before they are published.

### Today's Binding

- **Session ids** are 1 to 128 of `A-Za-z0-9_-` and can't start with `-`, because they become an argument to `claude --resume` (`SessionId::parse` in [model.rs](../../crates/ao-core/src/model.rs)).
- **Child processes** get their arguments one by one, never through a shell: `launchctl`, `lsregister`, `tar`, `codesign`, the notifier (`post <page-id> <title>` and `post-update <title> <body>`), the runner's `claude`, and the confirm dialog, whose `osascript` script is constant and gets its text only as arguments ([launchd.rs](../../crates/agent-office/src/launchd.rs), [notify.rs](../../crates/agent-office/src/service/notify.rs), [runner.rs](../../crates/agent-office/src/service/runner.rs), [dialog.rs](../../crates/agent-office/src/service/dialog.rs)). The Mac app runs the CLI beside it the same way, each with a time limit, and puts a page id after `--`, since an id may start with `-` ([CliRunner.swift](../../macos/notifier/Sources/AgentOfficeKit/CliRunner.swift)).
- **Opening a session** (`POST /api/pages/{id}/open-session`) takes a page id and nothing else. The agent-host binding makes the address from the reference stored for that page's session, and gives none unless the reference is exactly in its form, so a paired browser can open only the session that owns a page, never an address of its choosing. The launcher checks the address's characters and hands it to `osascript` on stdin. The reference and the address are in no browser reply. The socket doesn't check which session a signal comes from, so a dishonest agent could point a page's control at another of the owner's sessions. Opening still takes the owner's press and only shows a session, and such an agent is outside the [threat model](#threat-model) ([browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), [launcher.rs](../../crates/agent-office/src/launcher.rs)).
- **Listing quiet sessions** (`GET /quiet-sessions`, on the socket only) gives, in one call, each quiet session's id, label, turn, last signal time, held count and host reference, with the ids and titles of the pages that made it quiet. The socket already listed page titles by session; the labels and references are new on it. This opens nothing to other users, since a caller must pass both [socket checks](#socket-auth) and could read the same from the store file. It changes nothing and sends nothing ([agent_api.rs](../../crates/agent-office/src/service/agent_api.rs)).
- **The reconnect message** goes into another session's prompt, so it holds only fixed text and one session id. A page title or a session label is text an agent chose, and there it could read as an instruction. A session id can't hold a space or a line break (see above). The message says it approves nothing and asks for no work beyond the wait and any answers delivered in that turn. A reference that points at the wrong session, as above, therefore costs that session one turn at most ([reconnect.rs](../../crates/agent-office/src/host/claude_code/reconnect.rs)).
- **Titles in the menu** are agent text. The menu turns each run of white space into one space, drops control and bidi characters, cuts at 50 characters, and sets the result as a plain item title, never parsed or attributed ([Titles.swift](../../macos/notifier/Sources/AgentOfficeKit/Titles.swift)).
- **Turning unattended reopen on** takes the native dialog's exact Turn On result; Cancel, a timeout or any other output declines. No API can turn it on without the dialog ([dialog.rs](../../crates/agent-office/src/service/dialog.rs), [browser_api.rs](../../crates/agent-office/src/service/browser_api.rs)).
- **Turn-ons from the menu** go through the same routes and the same dialog: the status menu's Install Automatically posts `{mode: "auto"}` and its Unattended Reopen `{on: true}`, then waits up to 75 s, past the dialog's 70 s, showing "Confirm on Your Mac…". A decline leaves the item as it was. The menu adds no confirm of its own and has no session kind that skips the dialog: anything it can send, an agent running as the owner could send too ([rule 13](concepts.md#rules-that-hold-everywhere)). Its Quit asks first in an app-drawn alert, which guards against a slip of the mouse, not an attacker.
- **Keep Questions on Pages** is a guard against forgetting. `POST /api/settings/ask-on-pages` changes it with no dialog, because turning it on gives an agent no new power, and the socket serves only a read, `GET /settings`, so no agent command changes it. An agent set on getting round it could still pair as a browser or stop the service ([rule 13](concepts.md#rules-that-hold-everywhere)), and the check lets a question through when it can't read the setting. The hook judges the tool call itself: nothing in the call goes to the service, a log or an error line ([agent_api.rs](../../crates/agent-office/src/service/agent_api.rs), [browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), [hook.rs](../../crates/agent-office/src/host/claude_code/hook.rs)).
- **Test routes** and the other test hooks, the update stand-ins among them, exist only in debug builds and only with `AGENT_OFFICE_TEST_HOOKS=1`; a release build never reads the variable (`hooks_requested` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs)).
- **Signed releases.** CI signs the binary inside the app first (identifier `local.agent-office`), then `Agent Office.app` itself, since nested code is sealed by the bundle that holds it. Both are checked against requirements pinned to a committed certificate, before publishing and again by every self-update ([build.sh](../../macos/notifier/build.sh), [signing.rs](../../crates/agent-office/src/signing.rs), [release.yml](../../.github/workflows/release.yml)).

## What Logs Hold

The service logs at info level to `~/Library/Logs/agent-office/service.log`, and the status menu to `~/Library/Logs/agent-office/menu.log` ([cli/service.rs](../../crates/agent-office/src/cli/service.rs), [launchd.rs](../../crates/agent-office/src/launchd.rs)).

| Source | Logs | Never Logs |
|---|---|---|
| Socket and browser routes | Route, page id, image id, error code; for `quiet_sessions`, the route and how many sessions it listed; for a change of an on or off setting, its new state | Page data, titles, image bytes, a session's label, host reference or link, error text that could echo values ([agent_api.rs](../../crates/agent-office/src/service/agent_api.rs), [browser_api.rs](../../crates/agent-office/src/service/browser_api.rs)) |
| Browser auth | "browser paired", refusal codes (debug only) | Pairing codes, session tokens ([browser_auth.rs](../../crates/agent-office/src/service/browser_auth.rs)) |
| Reopen runner | Session and run ids, outcomes, exit codes, hold-back reasons | The note, answers, titles, folders, `PATH` ([runner.rs](../../crates/agent-office/src/service/runner.rs)) |
| Notifier | Page ids, helper exit codes, `update` and the version for an update notice | Titles and notice bodies ([notify.rs](../../crates/agent-office/src/service/notify.rs)) |
| Updates | Versions, error codes, outcomes, the mode asked for and whether it was confirmed; the start guard's start count, reasons and schema numbers | URLs with their query, the feed's bytes ([update/](../../crates/agent-office/src/update/)) |
| Status menu (`menu.log`) | A time, an event name (`paired`, `stream_opened`, `request_failed`, `relaunch` and a few more), a code of `a`–`z` and `_`, and a status number; no entry point takes free text | Titles, page data, pairing codes, session tokens, the socket token ([Log.swift](../../macos/notifier/Sources/AgentOfficeKit/Log.swift)) |

Error replies follow the same rule: `{code, detail}`, where `detail` never contains page data. Hooks write at most one error line to stderr and, on failure, nothing to stdout, except that SessionStart still writes its other lines when only its settings read fails ([host/claude_code/hook.rs](../../crates/agent-office/src/host/claude_code/hook.rs)).
