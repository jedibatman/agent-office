# Agent Office Architecture

Agent Office is a small office between coding agents and the one person they work for. An agent puts a question in front of its owner as a page in the browser, and the owner's answer goes back to the agent session that asked, tied to the version the owner saw. Answers are held until the session takes them, and delivery is at least once and fenced by claim tokens, so an answer is never lost and never taken by two claimers. Today it runs with [Claude Code as the agent host](bindings/agent-host/claude-code.md) on [macOS as the platform](bindings/platform/macos.md).

## Pages in This Folder

Read the pages in table order. The concepts page names the roles, the contracts between them and the rules every binding keeps, in neutral terms. The two component contracts say what any agent host and any platform must provide. The binding pages show how today's tools meet each capability, and how clean the boundary is in code. The last four pages describe the system as built. Requirements live in [`openspec/specs/`](../../openspec/specs/); these pages link to them rather than restating them.

| Page | Covers |
|---|---|
| [concepts.md](concepts.md) | Roles, contracts, rules that hold everywhere, neutral flows, glossary |
| [bindings/agent-host/README.md](bindings/agent-host/README.md) | Component contract: what any agent host must provide |
| [bindings/platform/README.md](bindings/platform/README.md) | Component contract: what any platform must provide |
| [bindings/agent-host/claude-code.md](bindings/agent-host/claude-code.md) | How Claude Code meets the agent-host contract, with each boundary's status in code |
| [bindings/platform/macos.md](bindings/platform/macos.md) | How macOS meets the platform contract, with each boundary's status in code |
| [runtime.md](runtime.md) | Processes, the LaunchAgent, files, listeners, startup, live updates, timers |
| [storage.md](storage.md) | SQLite settings, the store thread, tables, migrations, schema version, retention |
| [flows.md](flows.md) | Publish to delivery, the Question Check, replies and threads, the answer lifecycle, unattended reopen, state, delete, opening a session, install, release |
| [security.md](security.md) | Threat model, socket and browser auth, CSP, report sanitising, logs |

## Roles in Context

This shows the roles from the [concepts page](concepts.md#roles) and how they reach each other: the owner works through the Owner UI, agents work through the Agent Client, and everything meets in the Office Service.

```mermaid
flowchart LR
  owner["Owner"]
  subgraph UI["Owner UI"]
    browserapp["Browser app"]
    statusmenu["Status menu"]
  end
  client["Agent Client"]
  platform["Platform"]
  subgraph HOST["Agent Host"]
    subgraph SESSION["Agent Session"]
      agent["Agent"]
      integration["Host Integration"]
    end
  end
  subgraph OFFICE["Office Service"]
    pagestore["Page Store"]
    ledger["Answer Ledger"]
    registry["Session Registry"]
    feed["Change Feed"]
    attention["Attention Policy"]
    reopen["Reopen Policy"]
    access["Owner Access"]
  end
  owner -->|"reads and answers"| browserapp
  owner -->|"sees what waits, acts on settings"| statusmenu
  UI -->|"Owner Channel"| OFFICE
  agent -->|"runs"| client
  integration -->|"runs"| client
  client -->|"Agent Channel"| OFFICE
  pagestore --> feed
  ledger --> feed
  registry --> feed
  feed --> attention
  feed --> reopen
  OFFICE -->|"Liveness Check, Wake and Headless Resume"| HOST
  OFFICE -->|"notify, ask consent, open the browser or a session, fetch releases"| platform
  platform -->|"Owner Notification and Consent Prompt"| owner
```

## Purpose and Scope

### Why It Exists

Agent Office is a small, local replacement for It, a tool the owner used for the same job. Four things drove the switch:

- **The licence.** It's licence terms don't fit the owner's long-term use, and most of the owner's pages are work pages.
- **The name.** "It" is hard to say, search for and talk about.
- **The weight.** It runs more machinery than the owner's narrow use needs, and on a loaded Mac it answered slowly.
- **The narrow use.** The owner used a small slice of It: a handful of page types, almost all from Claude Code, on the desktop. A tool built for that slice is much smaller.

### Goals

Each goal below is met by the code today.

1. Agents publish eight page types, drawn by the UI from data the agent sends: `options`, `decisions`, `plan`, `draft`, `checks`, `work`, `report` and `blocks` (`PageType` in [model.rs](../../crates/ao-core/src/model.rs)).
2. Reports are script-free Markdown or HTML. The owner can comment on them, and on every other page type, on selected text or on a whole item; the comments go back to the agent (`AnswerKind::Comment`).
3. Every page has a box for a message to its agent (`AnswerKind::Message`).
4. Answers are held until the asking session takes them, however late ([answers.rs](../../crates/ao-core/src/answers.rs)).
5. An answer is tied to the version the owner saw, stored once per client id, and refused if the page has moved on (`Store::submit_answer`).
6. A Waiting on You list shows every open question, the menu bar shows how many wait, and a macOS notification appears when a page starts waiting ([notify.rs](../../crates/agent-office/src/service/notify.rs), [MenuModel.swift](../../macos/notifier/Sources/AgentOfficeKit/MenuModel.swift)).
7. A page can ask for its closed session to be reopened unattended once the owner has turned that on ([runner.rs](../../crates/agent-office/src/service/runner.rs)).
8. Pages, answer status and lists update live, with no reload and no polling; a reconnecting browser catches up ([events.rs](../../crates/ao-core/src/events.rs), [live.ts](../../web/src/live.ts)).
9. It stays responsive on a heavily loaded Mac and uses little memory when idle (see Performance Targets).

### Non-Goals and Anti-Goals

Not built, and not planned for this version: several Macs sharing pages, showing a page on a chosen display, embeds, camera, microphone, file uploads by the owner, telemetry, a tour, and importing old It pages. Images that agents add to their pages are built ([concepts.md](concepts.md#agent-to-office-service)). Self-update is built: the service checks a signed feed and installs new releases ([flows.md](flows.md#self-update)). Longer-range ideas (pages agents write themselves, phone access, more agent apps, an MCP adapter) live in the roadmap, `docs/roadmap.md`.

The tool has failed, even if it works, if any of these happen:

- An answer acts on something the owner didn't see, or the same answer acts twice.
- An agent runs unattended on a page the owner didn't allow, or makes writes nobody approved.
- The tool slows down or looks dead when the Mac is busy.
- Long-lived secrets sit in plain files, or any secret shows up in the process list.
- Agent-supplied text runs as script in the tool's own UI.

### Approaches Considered

- **One Rust service (chosen).** One native binary is both the CLI and the service: a small, steady footprint, no garbage-collection pauses, and strong compile-time checks for the answer state machine, which matters because agents write most of the code. The cost is slower builds.
- **Go.** Simpler and quicker to iterate, with weaker compile-time checks. The runner-up.
- **.NET.** Heavier than both, and familiarity matters less when agents write the code.
- **Built around MCP.** It would still need a service to hold answers for hours, and MCP Apps assume pages run their own scripts.
- **Convex as the database.** A second program and live queries that keep re-running. Agent Office gets live updates from its own change events on top of SQLite instead.
- **TypeScript on Bun.** The owner didn't want it.

### Performance Targets

- **Idle:** under 30 MB resident one minute after start, and no polling beyond the 5 s lease sweep and the hourly prune ([service-lifecycle spec](../../openspec/specs/service-lifecycle/spec.md)).
- **Page loads:** under 200 ms at the 95th percentile on an idle Mac ([browser-ui spec](../../openspec/specs/browser-ui/spec.md)).
- **Under load:** `service status` takes liveness from the service lock, never from a timeout, so a slow Mac reads "running (slow)", not "not running" (`status` in [cli/service.rs](../../crates/agent-office/src/cli/service.rs)). `/ping` and `/healthz` answer without touching the store thread ([agent_api.rs](../../crates/agent-office/src/service/agent_api.rs)).

### One Page, One Tool

While It and Agent Office ran side by side, a page lived in exactly one tool, so the two never delivered the same answer. Agent Office has its own plugin and skill, and the service refuses It's port range (see [runtime.md](runtime.md)).

## Component Map

The Rust code is two crates. `ao-core` is the data model and the store; `agent-office` is the binary. The store engine (SQLite) and the web app with its live-update stream are portable choices, not bindings: they would stay the same under another agent host or platform. The plugins belong to today's agent hosts, and the Mac app's own code (the notifier and the status menu) and the release tooling to today's platform ([binding pages](bindings/)).

Everything installed ships as one Mac app, `~/Applications/Agent Office.app`: `Contents/MacOS/agent-office` is the Rust binary (service and CLI), and `Contents/MacOS/Agent Office`, the app's main program, is the Swift helper that posts notifications and is also the status menu. The home holds data and never the installed app; its only app copies are downloads and the kept previous app under `updates/`.

| Module | What It Does |
|---|---|
| [db.rs](../../crates/ao-core/src/db.rs) | Opens SQLite, applies migrations, writes the backup before a table rebuild |
| [store.rs](../../crates/ao-core/src/store.rs) | `Store`, the one connection; write transactions that send events only after commit |
| [events.rs](../../crates/ao-core/src/events.rs) | `Event`, `Envelope` (`boot`, `seq`) and the broadcast `EventBus` |
| [model.rs](../../crates/ao-core/src/model.rs) | Ids, `PageType`, `AnswerKind`, `AnswerStatus`, read-side views |
| [pages.rs](../../crates/ao-core/src/pages.rs) | Publish, take-over, changes of type, version pruning, state patches, delete, pin |
| [answers.rs](../../crates/ao-core/src/answers.rs) | Submit, claim, renew, ack, release, lease expiry, Waiting on You, prune |
| [assets.rs](../../crates/ao-core/src/assets.rs) | Images: the type and sides read from the header, stored once by SHA-256, pruning unused ones |
| [replies.rs](../../crates/ao-core/src/replies.rs) | An agent's reply to a message or comment, replies for a page, reading a thread back, and the check on a reply-back's thread |
| [sessions.rs](../../crates/ao-core/src/sessions.rs) | What the agent host's lifecycle signals report about each session: turn, agent host, folder, records folder, `PATH`, the host's reference; the session label and the open control's; the sessions that could need a reconnect; the sessions due a wake, and the marks that keep an answer to one |
| [runs.rs](../../crates/ao-core/src/runs.rs) | Unattended runs: candidates, opening under limits, Stop, closing |
| [browser.rs](../../crates/ao-core/src/browser.rs) | Pairing codes and browser sessions, stored as hashes |
| [settings.rs](../../crates/ao-core/src/settings.rs) | The owner's on or off settings: unattended reopen and Keep Questions on Pages |
| [updates.rs](../../crates/ao-core/src/updates.rs) | The update setting and state: mode, channel, what the last check found, set-aside versions, the last install and the one under way |
| [shapes.rs](../../crates/ao-core/src/shapes.rs) | Data, state and answer shape checks per page type, and size limits |
| [comment_items.rs](../../crates/ao-core/src/comment_items.rs) | What a comment can be on: the items and parts of each page type, and the check that a version has them |

| Module | What It Does |
|---|---|
| [main.rs](../../crates/agent-office/src/main.rs), [cli/](../../crates/agent-office/src/cli/) | The `agent-office` command: `publish`, `state`, `delete`, `asset` ([cli/asset.rs](../../crates/agent-office/src/cli/asset.rs)), `answer`, `reply`, `thread`, `answers`, `quiet-sessions` ([cli/quiet.rs](../../crates/agent-office/src/cli/quiet.rs)), `take`, `wait`, `open`, `hook`, `update`, `menu`, and `service run, install, uninstall, start, stop, status, check` |
| [service/mod.rs](../../crates/agent-office/src/service/mod.rs) | `run`: startup order, listeners, timers, shutdown |
| [service/store_thread.rs](../../crates/agent-office/src/service/store_thread.rs) | The thread that owns the `Store`; everything else sends it jobs |
| [service/agent_api.rs](../../crates/agent-office/src/service/agent_api.rs), [auth.rs](../../crates/agent-office/src/service/auth.rs) | Socket routes and their peer and token check; the TCP router |
| [service/browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), [browser_auth.rs](../../crates/agent-office/src/service/browser_auth.rs), [shell.rs](../../crates/agent-office/src/service/shell.rs) | Browser routes, the Host and Origin guard, pairing and the cookie, the embedded UI and security headers |
| [service/runner.rs](../../crates/agent-office/src/service/runner.rs) | Reopen runner and its guards |
| [service/process.rs](../../crates/agent-office/src/service/process.rs) | Pid checks, a process's start time and command line from `ps`, and whether a file can be run; shared by the runner and the agent-host binding |
| [service/notify.rs](../../crates/agent-office/src/service/notify.rs), [dialog.rs](../../crates/agent-office/src/service/dialog.rs), [waiters.rs](../../crates/agent-office/src/service/waiters.rs), [lock.rs](../../crates/agent-office/src/service/lock.rs) | Notifications, the confirm dialog, connected waits (their count and since when a session has had none), the single-instance lock |
| [service/waker.rs](../../crates/agent-office/src/service/waker.rs) | The wake loop: runs the host's command once in an idle, open session with answers waiting ([flows.md](flows.md#the-wake-by-the-service)) |
| [service/reach.rs](../../crates/agent-office/src/service/reach.rs) | Whether an answer would reach a session now, as its host sees it; behind "not listening" and the quiet sessions |
| [update/](../../crates/agent-office/src/update/) | Self-update: the HTTPS client, the signed manifest, the checker, the installer and its guards, the quiet-moment gate, update notices, what each start does, and the start guard that puts back a build that can't start ([guard.rs](../../crates/agent-office/src/update/guard.rs)) |
| [host/mod.rs](../../crates/agent-office/src/host/mod.rs) | The agent-host seam: the `AgentHost` trait the service uses, the `HostTools` trait the CLI and the installer use, and the lists of built-in hosts |
| [host/hooks.rs](../../crates/agent-office/src/host/hooks.rs), [host/delivery.rs](../../crates/agent-office/src/host/delivery.rs) | What `hook` does for every host: signals, claim, write and ack, Stop, and the delivery text |
| [host/skill.rs](../../crates/agent-office/src/host/skill.rs), [host/plugin_files.rs](../../crates/agent-office/src/host/plugin_files.rs), [host/program.rs](../../crates/agent-office/src/host/program.rs) | Each host's skill, built from one source and that host's own parts, with its version; a host's plugin folder, built beside the old one and swapped in; where a host's own program is looked for |
| [host/claude_code/](../../crates/agent-office/src/host/claude_code/) | The Claude Code binding: its side of the hooks, the environment reads, headless resume, the liveness check, the session link, the reconnect address and message, the embedded plugin and its install ([binding page](bindings/agent-host/claude-code.md)) |
| [host/codex/](../../crates/agent-office/src/host/codex/) | The Codex binding: its side of the hooks, the environment reads, the liveness check, the wake command, and its two plugins ([binding page](bindings/agent-host/codex.md)) |
| [launchd.rs](../../crates/agent-office/src/launchd.rs), [paths.rs](../../crates/agent-office/src/paths.rs) | Install and uninstall of the app and both LaunchAgents, `service start` and `stop`, the menu's job, file locations |
| [launcher.rs](../../crates/agent-office/src/launcher.rs) | Opens an address in the app that handles it, through `osascript`: the browser for `agent-office open`, a page's session for the browser route |
| [build.rs](../../crates/agent-office/build.rs), [version.rs](../../crates/agent-office/src/version.rs), [signing.rs](../../crates/agent-office/src/signing.rs) | Embeds the built UI, stamps the version and the repo the update feed comes from, holds the pinned code-signing requirements |

Outside the crates:

- **Web UI** ([web/src/](../../web/src/)): Vue 3 and vue-router. [main.ts](../../web/src/main.ts) pairs and mounts; [router.ts](../../web/src/router.ts) has the list, Waiting on You, page and settings routes; [live.ts](../../web/src/live.ts), [share.ts](../../web/src/share.ts) and [events.ts](../../web/src/events.ts) keep views current; [answer/](../../web/src/answer/) stages and sends answers through [outbox.ts](../../web/src/answer/outbox.ts); [pages/](../../web/src/pages/), [blocks/](../../web/src/blocks/) and [report/](../../web/src/report/) draw the page types; [code/](../../web/src/code/) colours code through one seam, [highlight.ts](../../web/src/code/highlight.ts), behind which [shiki.ts](../../web/src/code/shiki.ts), the only file that imports Shiki, runs VS Code's grammars on Shiki's WebAssembly engine, loaded at idle in a chunk of its own; [CodeView.vue](../../web/src/code/CodeView.vue) draws code as rows, plain at once and coloured when ready, with token colours as classes in one constructed stylesheet ([colours.ts](../../web/src/code/colours.ts)), and every Markdown fence is one, in a Markdown report's shadow root too; a `diff` or `patch` fence is parsed in the browser ([patch.ts](../../web/src/code/patch.ts)) and drawn file by file by [DiffView.vue](../../web/src/code/DiffView.vue), or as code when it doesn't parse; a Markdown file in it can also be shown Rendered, as one formatted document with its changes marked, matched by [renderedModel.ts](../../web/src/code/renderedModel.ts) and drawn by [RenderedDiff.ts](../../web/src/code/RenderedDiff.ts) beside its rows, which stay in the page, hidden; in reports [ReportBody.vue](../../web/src/report/ReportBody.vue) waits for the views' colours before comments are painted. [comment/](../../web/src/comment/) holds comments, on every page type: [CommentSurface.vue](../../web/src/comment/CommentSurface.vue), which the page view mounts once, right after the form or [ReportView.vue](../../web/src/report/ReportView.vue), owns their selection, cards and sending. It works in one or two roots, the page's article and a report's shadow root, and paints again, at most once a frame, when either changes. What can be commented on is the service's list, built again in the browser by [items.ts](../../web/src/comment/items.ts) and held to it by the shared cases in [comment_items.json](../../crates/ao-core/tests/fixtures/comment_items.json). The page components mark those items and their texts through [context.ts](../../web/src/comment/context.ts), and unmarked text takes no comment; [anchor.ts](../../web/src/comment/anchor.ts) turns a selection into an anchor and finds an anchor's place on the version shown. A comment on a file shown Rendered is still anchored to the patch's rows: [rendered.ts](../../web/src/comment/rendered.ts) moves selections onto them, and highlights onto the words Rendered draws. The threads and their states come from [threads.ts](../../web/src/comment/threads.ts); their highlights are CSS Custom Highlights over both roots, styled by [highlight.css](../../web/src/comment/highlight.css), and their hover rings and markers are drawn by [CommentLayer.vue](../../web/src/comment/CommentLayer.vue), a layer over the article, never in a shadow root, measured per text node by [layer.ts](../../web/src/comment/layer.ts). [mockups/](../../web/src/mockups/) draws the images agents attach to options, asks and image blocks: [images.ts](../../web/src/mockups/images.ts) fetches each one's bytes once per page view and decodes them one at a time, [MockupCanvas.vue](../../web/src/mockups/MockupCanvas.vue) draws them on a canvas, [MockupThumb.vue](../../web/src/mockups/MockupThumb.vue) is the picture on the page that opens the full-size view, and [MockupHost.vue](../../web/src/mockups/MockupHost.vue) holds the page's one [MockupViewer.vue](../../web/src/mockups/MockupViewer.vue). `build.rs` embeds `web/dist` into the binary.
- **Claude Code's plugin** ([plugin/](../../plugin/)): [hooks.json](../../plugin/hooks/hooks.json) runs `agent-office hook <event>` on SessionStart, UserPromptSubmit, PostToolUse and Stop, and on PreToolUse for the two tools that can ask the owner something; [SKILL.md](../../plugin/skills/agent-office/SKILL.md) teaches agents the page types and answer rules. The binary carries it and `service install` writes it out.
- **Codex's two plugins** ([codex/](../../codex/)): one holds the hooks ([hooks.json](../../codex/hooks-plugin/hooks/hooks.json)), which never change, because the owner has to approve them again when they do. The other holds the skill, made from Claude Code's `SKILL.md` and [skill-parts.md](../../codex/skill-parts.md). The binary carries both and `service install` writes them out.
- **Mac app** ([macos/notifier/](../../macos/notifier/)): a Swift package whose product is the app's main program, bundle id `local.agent-office.notify`. Its verbs: `post` and `post-update` post a notification; `menu` runs the status menu under its own LaunchAgent; no arguments is an open from Spotlight, Finder or the Dock (or a click while no menu runs), which runs `agent-office service start` ([main.swift](../../macos/notifier/Sources/agent-office-notifier/main.swift)). The logic (pairing, the Owner Channel client, the event stream, the menu's model, title cleaning, the relaunch rule, the log) is the `AgentOfficeKit` library, unit-tested with `swift test`; `MenuController.swift` is the AppKit glue around it, and `CheckNowView.swift` the one menu item it draws itself. [build.sh](../../macos/notifier/build.sh) builds it and assembles `target/app/Agent Office.app` with the Rust binary inside, signing the inner binary first, then the app.
- **Release tooling** ([release.yml](../../.github/workflows/release.yml), [test.yml](../../.github/workflows/test.yml), [pr.yml](../../.github/workflows/pr.yml), [scripts/release/](../../scripts/release/)): builds, signs, smoke-tests and publishes a GitHub release on each code merge to `main` and, once every test suite passes, on each `vX.Y.Z` tag, or when started by hand. `pr.yml` publishes nothing: it runs the suites that work on Linux on each pull request.

## Runtime Topology

This is the as-built view of the roles in [Roles in Context](#roles-in-context), on today's bindings, showing the processes and how they talk: agents and hooks reach the service through the CLI on the socket, browsers and the status menu reach it on loopback TCP, and changes flow out as events, once they are committed (whether an answer would reach a session is never stored, and goes out as the service finds it).

```mermaid
flowchart LR
  subgraph CC["Claude Code or Codex session"]
    agent["Agent"]
    hooks["Plugin hooks"]
  end
  cli["agent-office CLI"]
  subgraph SVC["agent-office service run, kept alive by launchd"]
    sock["Unix socket API"]
    tcp["Loopback TCP 127.0.0.1:4790"]
    store["Store thread and SQLite"]
    bus["Event bus"]
    runner["Reopen runner"]
    waker["Wake loop"]
    notifier["Notifier task"]
  end
  browser["Browser tabs"]
  menu["Status menu, kept alive by launchd"]
  helper["Notifier (post)"]
  run["claude --resume run"]
  agent -->|"runs"| cli
  hooks -->|"run"| cli
  cli -->|"token and same user"| sock
  browser -->|"cookie and guard"| tcp
  menu -->|"pairs: token and same user"| sock
  menu -->|"session token and guard"| tcp
  sock --> store
  tcp --> store
  store -->|"after commit"| bus
  sock -->|"first wait connects, last one ends"| bus
  waker -->|"found closed, or an answer stuck"| bus
  bus -->|"SSE"| sock
  bus -->|"SSE"| tcp
  bus --> runner
  bus --> waker
  waker -->|"runs codex queue, which starts a turn"| CC
  bus --> notifier
  notifier -->|"post"| helper
  helper -->|"on click runs open"| cli
  menu -->|"runs open, service start and stop"| cli
  runner -->|"spawns"| run
  run -->|"runs"| cli
```

## Domain Model and Glossary

These are the as-built terms; the neutral terms are in the [concepts glossary](concepts.md#glossary). Where an as-built name differs from its role, the role is named next to it.

Agent Office is the product's name; `agent-office` is the command, the binary and the service's id (in paths, the LaunchAgent label `local.agent-office` and the plugin name). The architecture docs follow that split.

- **Page:** what an agent publishes. An id of 1 to 64 characters from `a-z`, `0-9` and `-`, a type, a title, an owning session and a current version (`pages` table, [pages.rs](../../crates/ao-core/src/pages.rs)).
- **Page type:** one of the eight in `PageType`. Question types (`options`, `decisions`, `plan`, `draft`, `blocks`) ask something; `checks` and `work` only show status; `report` is text to read. Every type takes comments. A page's type is its current version's: a new version can change it, except to or from `checks` and `work` ([flows.md](flows.md#when-a-page-changes-type)).
- **Version:** each publish of a page id makes the next version, which keeps the type it was published as. The last 10 are kept. A deleted id keeps counting from where it stopped (`deleted_pages`).
- **State (live state):** small live data on a page (status line, result, check steps, work rows) that the agent changes with a JSON merge patch, without a new version. It carries a revision for "only if unchanged" patches (`Store::patch_state`).
- **Answer:** what the owner (or an agent) sends to a page. Its kind is `answer` (the page's own form, for the current version only), `message` (the message box) or `comment` (on something on the page: selected words, or a whole item, named by its anchor). Each has a client id, so a resend is stored once, and a status: `held`, `claimed`, `taken` or `set_aside` (`AnswerStatus`).
- **Reply:** an agent's answer, in place, to a person's message or comment, on any page type. It names the answer it replies to and its thread, and is stored by the session that owns the page. A reply is not an answer: it is never held, claimed or delivered, and doesn't count for Waiting on You or unattended reopen (`replies` table, [replies.rs](../../crates/ao-core/src/replies.rs)).
- **Thread:** a person's message or comment, then its replies and the person's reply-backs in time order. A comment can be replied back to before any reply; a message can't. A reply-back is an ordinary person-made `message` whose `data` carries `thread`, the first entry's id, so it is held and delivered like any message. Threads are one level deep. They and every comment are kept until their page is deleted ([storage.md](storage.md#retention)).
- **Session (an Agent Session):** the agent host's session id, the id of that host (`host`, today `claude-code` or `codex`), its folder, its records folder (`records_dir`: Claude Code's config dir, or Codex's home), its turn (`busy` or `idle`), the `PATH` its lifecycle signals report and the host's own reference for it (`host_ref`, today only the Claude desktop app's session id) ([sessions.rs](../../crates/ao-core/src/sessions.rs)). A page belongs to the session that last published it; publishing from another session takes the page over, with its held answers.
- **Claim:** a fenced hold on a held answer: a random token and a 30 s lease. Only the token's holder can renew, ack or release it; an expired lease returns the answer to `held` ([answers.rs](../../crates/ao-core/src/answers.rs)).
- **Run (a Headless Resume started by the Reopen Policy):** one unattended `claude --resume` the service starts for a closed session, with the answers it claimed and how it ended ([runs.rs](../../crates/ao-core/src/runs.rs)).
- **Wake:** one run of `codex queue` for an idle, open Codex session with answers waiting. `answers.woken_ms` marks the answers it covered, so each gets one ([waker.rs](../../crates/agent-office/src/service/waker.rs)). A Claude Code session is woken by its own `agent-office wait` instead.
- **Person-made:** an answer saved through the browser route, the only route that sets `made_by_person`; a submit over the socket is never person-made, and a `made_by_person` field in it is ignored (`made_by_person` on `Answer` in [model.rs](../../crates/ao-core/src/model.rs), `submit` in [browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), `SubmitRequest` in [agent_api.rs](../../crates/agent-office/src/service/agent_api.rs)). Only person-made answers count for Waiting on You and can start an unattended run.
- **Pairing (part of Owner Access):** how a browser or the status menu gets in. `agent-office open` gets a one-use code from the socket and opens the UI with it in the URL fragment; the UI trades it for a session cookie that lasts 30 days from its last use. The status menu gets its own code from the socket and trades it at once, holding the session token in memory only ([security.md](security.md#pairing-and-the-session-cookie)).
- **Staged work and the outbox (in the Owner UI):** what the owner has picked on a page but not sent is staged work, kept per page in the browser's local storage and carried to a new version of the same type where the item is unchanged ([staged.ts](../../web/src/answer/staged.ts)). A draft edit that a new version rewrites moves to a second record beside it, the page's earlier edits, each with the version it was last on. A Submit marks the ones on offer with its client id, and they go once the page lists that answer; closing or deleting the page clears the record ([earlier.ts](../../web/src/answer/earlier.ts)). When the page becomes another type, no staged pick carries over, and the text the owner had typed joins that record as kept text, listed above the page to copy. It goes by the same rules, or when the owner dismisses it ([keptText.ts](../../web/src/answer/keptText.ts)). Once sent, an answer, message or comment sits in the outbox, in memory and one per tab, which retries network errors and 5xx replies with the same client id until the service saves it once or refuses it ([outbox.ts](../../web/src/answer/outbox.ts)).
- **Waiting on You:** question pages that are neither closed nor being rewritten and whose current version has no person-made `answer` that is held, claimed or taken. It is a query, not a stored list (`Store::waiting_on_you`).
- **Work board:** the shared Work Status page, id `work-status`, type `work`, where each session keeps its own row in state. An agent needs `--force` to delete a work page ([SKILL.md](../../plugin/skills/agent-office/SKILL.md), `DeleteBy` in [model.rs](../../crates/ao-core/src/model.rs)).
- **Home (the Private Home):** the service's folder, `~/Library/Application Support/agent-office` unless `AGENT_OFFICE_HOME` names another ([paths.rs](../../crates/agent-office/src/paths.rs)).
- **Boot and seq (a Change Feed position):** every event's position. `boot` is new each time the store opens; `seq` counts up from 1. A read carries the position it was taken at ([events.rs](../../crates/ao-core/src/events.rs)).

## Design Choices as Built

These are what the code does, not decisions the owner recorded. Each has a consequence worth knowing.

- **At-least-once delivery.** `take` and the hooks claim, write, flush and only then ack (`claim_write_ack` in [take.rs](../../crates/agent-office/src/cli/take.rs)). Consequence: a crash between the write and the ack delivers the answer again after its 30 s lease ends; it is never lost.
- **A token file for the socket.** The service writes a new 32-byte token to `<home>/socket-token` (mode 0600) on every start, and the CLI reads it afresh for each request, retrying once on a 401 ([auth.rs](../../crates/agent-office/src/service/auth.rs), [client.rs](../../crates/agent-office/src/cli/client.rs)). Consequence: any process running as the owner can read it, which the threat model accepts; nothing secret goes on a command line.
- **Events say "read again", not "here is the change".** Events carry ids, numbers and statuses, never page content, so the UI re-reads a view when a newer relevant event arrives, and re-reads everything when the stream reopens or a `resync` arrives ([live.ts](../../web/src/live.ts)). Consequence: there is no event replay to get wrong, at the cost of one read per relevant change.
- **One fixed port.** The installed service always listens on `127.0.0.1:4790`; the plist sets no `AGENT_OFFICE_PORT` ([launchd.rs](../../crates/agent-office/src/launchd.rs), [service/mod.rs](../../crates/agent-office/src/service/mod.rs)). Consequence: if something else holds 4790 the service can't start, and launchd retries it every 10 s.
- **The page-type list lives in several places, at least these:** `PageType` in [model.rs](../../crates/ao-core/src/model.rs), the `CHECK` on `pages.type` in the migrations, [shapes.rs](../../crates/ao-core/src/shapes.rs), the Waiting on You query in [answers.rs](../../crates/ao-core/src/answers.rs), [types.ts](../../web/src/types.ts), [pages/defaults.ts](../../web/src/pages/defaults.ts), [icons/map.ts](../../web/src/icons/map.ts), [answer/payloads.ts](../../web/src/answer/payloads.ts), [answer/submitted.ts](../../web/src/answer/submitted.ts), [answer/staged.ts](../../web/src/answer/staged.ts), [answer/carry.ts](../../web/src/answer/carry.ts), [preview/PagePreview.vue](../../web/src/preview/PagePreview.vue) and [SKILL.md](../../plugin/skills/agent-office/SKILL.md), and in the docs [README.md](../../README.md), [guide.md](../guide.md), [concepts.md](concepts.md) and this overview. Consequence: a new type touches all of them, and the `CHECK` needs a table rebuild, as migration 6 did.
- **Reliance on Claude Code's own files.** Before a reopen, the Claude Code binding reads the undocumented `<records folder>/sessions/*.json` files and the transcript's change time to tell whether a session is closed ([liveness.rs](../../crates/agent-office/src/host/claude_code/liveness.rs)). Consequence: a file it can't read counts as live, and a missing `sessions` folder holds runs back, so a format change or a moved folder stops runs rather than forking a live session.
- **Reliance on Codex's lock files.** Before a wake, and to say whether a session is listening, the Codex binding reads whether `<records folder>/thread-writer-locks/<id>.lock` is locked, which isn't documented ([liveness.rs](../../crates/agent-office/src/host/codex/liveness.rs)). Consequence: if Codex moves it, wakes stop and pages say "not listening"; no message is sent on a guess.
- **Hooks run the first `agent-office` on `PATH`** ([Claude Code's](../../plugin/hooks/hooks.json), and [Codex's](../../codex/hooks-plugin/hooks/hooks.json), which also look in `~/.local/bin` last). Consequence: an older binary earlier on `PATH` runs the hooks instead of the installed one.
- **The code isn't split along the roles.** On purpose: the use is narrow, with one platform and two agent hosts, so the code has no layer per role in [concepts.md](concepts.md). The [binding pages](bindings/) report, per capability, whether a real boundary exists in code. Two seams are explicit: the agent host, behind the `AgentHost` and `HostTools` traits in [host/mod.rs](../../crates/agent-office/src/host/mod.rs), which serve every built-in host side by side, and Owner Notification, behind the `Notifier` trait in [notify.rs](../../crates/agent-office/src/service/notify.rs). What still touches code outside the agent-host binding is listed on its [binding page](bindings/agent-host/claude-code.md#where-the-binding-reaches-into-core). Consequence: another agent host would be a new module under `host/` and an entry in two lists; a second platform would first have to cut the platform's seams.
- **Install restarts the service.** `service install` boots out the loaded service and the menu and bootstraps both again (`install` in [launchd.rs](../../crates/agent-office/src/launchd.rs)). Consequence: open unattended runs are ended and recorded as `service-restarted`, background waits reconnect within 30 s, a wake on its way is finished or taken back ([runtime.md](runtime.md#startup-order)), and browsers and the menu re-read on the new `boot`.
- **One app in `~/Applications`.** The service binary, the notifier and the menu are one bundle, keeping the notifier's old id `local.agent-office.notify` ([launchd.rs](../../crates/agent-office/src/launchd.rs), [Info.plist](../../macos/notifier/Info.plist)). Consequence: install and self-update replace everything in one rename and need no admin rights, so nothing is ever half swapped; Notification Center keeps its entry and the signing pins stay. Dragging the app to the Trash leaves both LaunchAgents pointing at nothing, so `service uninstall` is the way out.
- **Quit stops Agent Office.** The menu's Quit runs `agent-office service stop` and exits 0, and its LaunchAgent restarts it only after a crash or a non-zero exit ([MenuController.swift](../../macos/notifier/Sources/agent-office-notifier/MenuController.swift), `render_menu_plist` in [launchd.rs](../../crates/agent-office/src/launchd.rs)). Consequence: after Quit nothing runs until the owner opens the app, runs `agent-office service start`, or logs in again; meanwhile agents can't publish or take answers.

## Known Gaps

Things in the code that look like accidents rather than choices. Each is a candidate follow-up.

- **The schema version is a count.** `SCHEMA_VERSION` is the number of migrations, kept in `PRAGMA user_version` ([db.rs](../../crates/ao-core/src/db.rs)). Consequence: two branches that each add a migration claim the same number, and a database migrated by one looks up to date to the other, as `add-self-update` did before landing as 9 ([storage.md](storage.md)).
- **Some proxy setups can't reach the update feed.** The updater uses `HTTPS_PROXY` and `NO_PROXY` when set, else macOS's manual proxy settings ([update/http.rs](../../crates/agent-office/src/update/http.rs)). Consequence: proxy auto-configuration (PAC), auto-discovery, the bypass list and proxies that need a sign-in aren't supported, and a Mac behind one gets `fetch_failed` on every check.
- **The menu's AppKit glue has no automated test.** The menu's logic lives in `AgentOfficeKit` and is unit-tested, but `MenuController.swift`, `CheckNowView.swift` and the no-argument launch in [main.swift](../../macos/notifier/Sources/agent-office-notifier/main.swift) (the status item, item actions, Check Now's drawing, keyboard and spoken results, the confirm states, Quit, notification clicks, the version relaunch, and which process macOS hands a click or an open to) are checked by hand only. Consequence: a regression there shows up only in use or in the hands-on check.
- **VoiceOver doesn't speak Check Now's result.** The menu app posts "Checking for updates" and then the outcome as announcements (`announceCheck` in [MenuController.swift](../../macos/notifier/Sources/agent-office-notifier/MenuController.swift)), but on macOS 27.2.1 VoiceOver says neither. The likely cause, not proven, is that VoiceOver takes announcements only from the active app, which a menu bar app isn't. Consequence: someone using VoiceOver hears the result only by moving to the line under Check Now, which it reads.
- **The start guard can't be tried live without a broken release.** Its tests use test builds that fail on purpose (`AGENT_OFFICE_TEST_FAIL_START`, test hooks only) and a test app ([guard.rs](../../crates/agent-office/src/update/guard.rs)). Consequence: putting a build back on the owner's Mac is proved only by tests until a real release fails to start; it also protects only updates installed by a build that has the guard.
- **An unattended reopen runs what the session reported.** It starts the first `claude` on the `PATH` in the session's last signal, with that `PATH` and, for a records folder other than `~/.claude`, with `CLAUDE_CONFIG_DIR` ([resume.rs](../../crates/agent-office/src/host/claude_code/resume.rs)). Any program that can reach the socket can send such a signal for any session. Consequence: a sandboxed agent that can reach the socket could have its own program run outside its sandbox. It takes both keys of a reopen: a page that asked for one, and the owner's switch, which is off by default. A [wake](security.md#other-guards) had the same gap and no longer does.
- **The owner's own rules can widen an unattended run without limit.** A reopened Claude Code session refuses whatever it would have to ask about, but it still does what the owner's Claude Code allow rules and hooks approve ([what limits the run](bindings/agent-host/claude-code.md#capabilities)). Consequence: for an owner who allows everything, nothing limits a run that nobody watches, though the [agent-host contract](bindings/agent-host/README.md#headless-resume-optional) says something must. Unattended reopen is off until the owner turns it on. A limit is planned with [unattended reopen in Codex](../roadmap.md#codex-as-a-second-agent-host-owner-12312026).
- **A merge can publish a prerelease that fails a test.** Only a stable release waits for the test suites ([test.yml](../../.github/workflows/test.yml)). Each pull request runs the ones that work on Linux ([pr.yml](../../.github/workflows/pr.yml)), but GitHub doesn't require that check yet ([roadmap](../roadmap.md#in-progress-and-planned)), so a merge can go past a red or unfinished run. The Mac-only tests (the Swift tests, eleven Rust tests and one browser test) run only by hand or for a stable release. For a merge to `main`, the release workflow builds, signs, smoke-tests (version, signatures, `service check`) and publishes ([release.yml](../../.github/workflows/release.yml)). Consequence: a merge that breaks a test can still ship a prerelease, and a break that only a Mac shows goes unseen unless someone runs the Mac suite.
- **`sessions` and `deleted_pages` are never pruned.** The hourly prune covers answers, browser sessions, pairing codes, runs and unused images only; a `deleted_pages` row goes only when its id is published again ([service/mod.rs](../../crates/agent-office/src/service/mod.rs), [pages.rs](../../crates/ao-core/src/pages.rs)). Consequence: both tables grow for as long as the database lives.
- **A dependency change can stop the next release.** The release workflow refuses to publish when `THIRD-PARTY-NOTICES.md` is stale ([notices.sh](../../scripts/release/notices.sh)), but the check on pull requests leaves the notices out, since their list is made on Apple silicon, and Dependabot's security updates change lockfiles. Consequence: a dependency update merged without rerunning `notices.sh` leaves `main` without a release until a follow-up commit refreshes the file.
- **Comments and threads grow without bound on pages that are never deleted.** Comments, thread entries and replies are never pruned, only deleted with their page (`prune` in [answers.rs](../../crates/ao-core/src/answers.rs)). Consequence: the Work Status board, which is never deleted, keeps every comment and thread forever, and its page read grows with them, at an assumed 11 MB a year ([storage.md](storage.md#retention)). The owner accepted this for threads on 12/10/2026 and for comments on 12/23/2026; folding old threads would be a later change. A looping agent isn't limited either: nothing caps its replies or comments, and the only recovery is deleting the page.
- **Three unattended-reopen checks never ran on real hardware.** They were planned for the M5 trial week and recorded as not run at its close-out ([`switch-over-trial`](../../openspec/changes/archive/2026-12-17-switch-over-trial/design.md) D3, D6). The checks: whether Claude Code removes `~/.claude/sessions/` when nothing is open; whether a background `wait` and a reopened run each deliver an answer exactly once across an hour-long sleep; and whether archiving a Code-tab session leaves it reopenable (case 8). Consequence: the reopen paths that depend on the clock and on session files are covered only by tests, not by use.
- **Unseen replies are per tab.** Which comment replies you've read, the reply pill's notes behind the marker's dot and the index's, lives in the page view's memory ([replyNotes.ts](../../web/src/answer/replyNotes.ts), [`add-comment-popover`](../../openspec/changes/archive/2026-12-17-add-comment-popover/design.md) D22). For your Asks, unread answers and Hide on the pill are kept for the tab, so they outlast leaving the page but not a reload ([pillHidden.ts](../../web/src/answer/pillHidden.ts)). Consequence: a reload or another tab shows a replied comment as Replied with no dot, a reply read in one tab still shows as new in another, and an unanswered Ask's pill is back after a reload.
- **The finder's results don't fit phone-width windows.** Each result's state, owner and age columns keep fixed widths (`.finder-row` in [app.css](../../web/src/app.css)), so in windows 320 and 375 px wide nothing is left for the title, and the results list scrolls sideways inside the dialog, by 85 and 30 px. The page behind doesn't ([`fix-narrow-nav`](../../openspec/changes/archive/2026-12-23-fix-narrow-nav/), which left the finder out). Consequence: on a phone the finder shows no titles, so a page is easier to find with the page list's search.
- **A failed Pin or Open hides the title in a one-line row just above 48 rem.** The message sits beside the title and doesn't shrink (`.row-problem` in [app.css](../../web/src/app.css)), so "Not opened (open_failed)" leaves the title 0 px in a window 768 px wide, 15 px at 800 and 65 px at 850. Below 48 rem the message has a line of its own. Consequence: in a window about that wide, a row whose action failed doesn't show which page it is until the next press clears the message.
- **A killed test run leaves its test services running.** A Rust test stops the service it started when it ends or panics (`Drop` for `ServiceProcess` in [tests/common/mod.rs](../../crates/agent-office/tests/common/mod.rs)), and a browser test stops its own at the end ([harness.ts](../../web/e2e/harness.ts)). Neither does when the test process itself is killed, by a timeout or Ctrl+C for example. Consequence: a debug-build `agent-office service run` stays on a temporary home until someone stops it by its process id. It never touches the installed service. The fix is a separate change.
- **A damaged image is accepted.** The service reads only an image's header ([assets.rs](../../crates/ao-core/src/assets.rs)). Consequence: a file cut short after its header publishes normally, the owner sees "Mock-up didn't load", and the agent isn't told.

## More Detail

- [concepts.md](concepts.md), the [binding pages](bindings/), then [runtime.md](runtime.md), [storage.md](storage.md), [flows.md](flows.md), [security.md](security.md).
- Requirements by capability in [`openspec/specs/`](../../openspec/specs/): [page-store](../../openspec/specs/page-store/spec.md), [answers](../../openspec/specs/answers/spec.md), [agent-socket-api](../../openspec/specs/agent-socket-api/spec.md), [cli](../../openspec/specs/cli/spec.md), [live-updates](../../openspec/specs/live-updates/spec.md), [service-lifecycle](../../openspec/specs/service-lifecycle/spec.md), [browser-access](../../openspec/specs/browser-access/spec.md), [browser-api](../../openspec/specs/browser-api/spec.md), [browser-ui](../../openspec/specs/browser-ui/spec.md), [visual-identity](../../openspec/specs/visual-identity/spec.md), [claude-code-plugin](../../openspec/specs/claude-code-plugin/spec.md), [codex-plugin](../../openspec/specs/codex-plugin/spec.md), [session-tracking](../../openspec/specs/session-tracking/spec.md), [session-wake](../../openspec/specs/session-wake/spec.md), [unattended-reopen](../../openspec/specs/unattended-reopen/spec.md), [notifications](../../openspec/specs/notifications/spec.md), [release-delivery](../../openspec/specs/release-delivery/spec.md).
- The wake mechanism decisions: [0001](../decisions/0001-wake-idle-session.md), the background wait Claude Code uses; [0002](../decisions/0002-wake-by-session-push.md), the two routes beside it: reconnect, which is [built](flows.md#reconnect-a-quiet-session), and direct push, which isn't; and [0003](../decisions/0003-wake-codex-by-queue.md), the service waking Codex.
- Using it: [guide.md](../guide.md). Installing and running it: [operations.md](../operations.md). Building and testing it: [development.md](../development.md).
