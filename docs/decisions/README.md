# Decisions

Recorded decisions live in two places, decision records in this folder and the numbered decisions (D1, D2 …) in each OpenSpec change's `design.md`; this page indexes both.

## Decision Records

| Record | Decision |
|---|---|
| [0001](0001-wake-idle-session.md) | Waking an idle open session: a background `agent-office wait` (owner's pick, 12/3/2026) |
| [0002](0002-wake-by-session-push.md) | Waking a session by messaging it: surgical reconnect first, then direct push as an opt-in, beside the wait (owner's pick, 12/21/2026) |
| [0003](0003-wake-codex-by-queue.md) | Waking an idle Codex session: the service runs `codex queue` once, and the hooks deliver (owner's pick, 12/31/2026) |

## Decisions in Archived Changes

Oldest change first. Each change has one line on what it decided, then its numbers. Decisions are listed by title; numbers that only label an area or task group share one row. Archived changes are frozen, so their decisions read as they were made; what the code does today is in [`docs/architecture/`](../architecture/), and decisions made only in code are under Design Choices in the [architecture overview](../architecture/README.md#design-choices-as-built).

The numbers come from `grep -nE '^(### D[0-9]+|- \*\*D[0-9]+)' openspec/changes/archive/*/design.md`. Three archived changes have none: `add-wake-spike` has no numbered decisions (its outcome is record 0001), and `fix-notifier-icon-registration` and `add-manual-release-run` have no `design.md`.


### [`add-core-service`](../../openspec/changes/archive/2026-12-03-add-core-service/design.md)

M1. One Rust binary is both the CLI and a per-user launchd service; one in-process SQLite store is the only writer; an event after each change drives live updates; agents reach the service over an owner-only socket with a per-start token.

| Number | Decision |
|---|---|
| D1–D7 | Implementation choices by task: model and schema, pages and state, answers, events, service and socket, CLI, launchd and status |

### [`add-browser-ui`](../../openspec/changes/archive/2026-12-04-add-browser-ui/design.md)

M2. Vue 3 and Vite (replacing Preact), server-sent events for live updates, reports rendered by pulldown-cmark and cleaned by DOMPurify, and pnpm.

| Number | Decision |
|---|---|
| D1 | Owner Decisions (Decisions Page, 12/3/2026) |
| D2–D11 | Implementation choices by task group: pairing store, browser access, API routes, open command, web scaffold, page types, staging and submit, messages and Waiting on You, reports, acceptance |

### [`add-claude-code-plugin`](../../openspec/changes/archive/2026-12-04-add-claude-code-plugin/design.md)

M3. Idle sessions wake through a background `wait`; answers held under an old id after `/clear` stay there; Stop nudges a missing wait once; hooks run a CLI subcommand, so the plugin has no runtime of its own.

| Number | Decision |
|---|---|
| D1–D4 | Implementation choices by group: session tracking, socket routes, hook command, plugin and install |
| D5 | Owner Decisions (12/3/2026) |

### [`add-page-delete`](../../openspec/changes/archive/2026-12-04-add-page-delete/design.md)

Hard delete; an agent's delete is refused while answers are undelivered; the owner may delete any page after a confirm step; a reused id keeps counting versions; work pages need `--force`.

| Number | Decision |
|---|---|
| D1 | Owner Decisions (Decisions Page, 12/4/2026) |
| D2–D7 | Implementation choices by task group: store, socket route and CLI, browser route, browser UI, skill and docs, acceptance |

### [`add-unattended-reopen`](../../openspec/changes/archive/2026-12-04-add-unattended-reopen/design.md)

M4. One global setting confirmed in a native dialog, per-version eligibility, a runner with a fixed `dontAsk` mode, at most 2 runs, a 15-minute cap and Stop, and a notification for each page that starts waiting.

| Number | Decision |
|---|---|
| D1–D8 | Implementation choices by group: store, sessions and hooks, liveness and dialog, runner, browser routes, notifications, browser UI, skill and docs |

### [`add-card-layout`](../../openspec/changes/archive/2026-12-05-add-card-layout/design.md)

A List and Cards toggle in the toolbar, remembered per browser; cards about three across in the main column; the grid holds still only on focus and otherwise animates; every card draws a live preview near the screen.

| Number | Decision |
|---|---|
| D1 | Owner Choices (12/5/2026) |
| D2–D4, D8 | Implementation choices: layout switch, grid and tile, the held list in both layouts, docs |
| D5 | The Grid Follows Changes, Animated (Owner Note 1) |
| D6 | Details on the Tile, Not a Popover |
| D7 | Previews: Every Page Live, Rendered Near the Screen (Owner Note 2) |

### [`add-ux-polish`](../../openspec/changes/archive/2026-12-05-add-ux-polish/design.md)

One change in task groups: pins and last-change age kept in the service, the repo name as the owner label, an agent indicator from the turn, and short toasts.

| Number | Decision |
|---|---|
| D1 | Owner Decisions (Decisions Page, 12/4/2026) |
| D2–D9 | Implementation choices by task group: store, browser API, web data layer, page list, finder, toasts and indicator, accessibility, acceptance |

### [`add-visual-identity`](../../openspec/changes/archive/2026-12-05-add-visual-identity/design.md)

The Blueprint palette, a table-like list with icon columns and column headings, the system font, page cards on hover, focus and click, and `DESIGN.md` as the design system.

| Number | Decision |
|---|---|
| D1 | Owner Choices (12/5/2026) |
| D2–D6, D8–D14 | Implementation choices by area: `DESIGN.md`, tokens, type and motion, icons, list rows, live preview, finder pane, page store, batch route, confirm steps, loading states, app icon |
| D7 | Detail on Hover, Focus and Click: The Page Card |
| D15 | Theme Switch and Turn On (Plan Questions) |

### [`fix-print-mode-wait`](../../openspec/changes/archive/2026-12-05-fix-print-mode-wait/design.md)

Unattended `claude -p` sessions are recognised by `CLAUDE_CODE_SESSION_ATTENDED=0`; there `wait` refuses and the hooks stay quiet.

| Number | Decision |
|---|---|
| D1 | The signal is `CLAUDE_CODE_SESSION_ATTENDED`, exactly `0` (12/5/2026) |
| D2 | `wait` refuses rather than only the skill advising (12/5/2026) |
| D3 | `--timeout` still waits (12/5/2026) |
| D4 | The hooks treat an unattended session like an open run (12/5/2026) |

### [`switch-over`](../../openspec/changes/archive/2026-12-05-switch-over/design.md)

New pages go to agent-office from trial start while open It pages finish there; the skill is called `agent-office` and lives in this repo; a fresh Work Status board; `publish` prints the page link.

| Number | Decision |
|---|---|
| D1 | Owner Decisions (12/5/2026, in chat; the decisions page was not reachable remotely) |
| D2–D4 | Implementation choices by group: pattern mapping, page link, user-scope plugin |
| D5 | The Cut-Over, Trial and Decision Are Their Own Change |

### [`add-block-pages`](../../openspec/changes/archive/2026-12-06-add-block-pages/design.md)

Agents build pages from Building Blocks drawn by our UI, starting with richer inputs; the fixed page types stay.

| Number | Decision |
|---|---|
| D1 | Owner Choices (12/6/2026) |
| D2–D10 | Implementation choices by area: page type and data, answer, show-if, state rules, drawing, staging and carry-over, service, skill, docs |
| D11 | Fixed Types Stay |
| D12 | Where the Catalogue Goes Next |

### [`add-release-builds`](../../openspec/changes/archive/2026-12-06-add-release-builds/design.md)

An updater of our own on GitHub Releases read through the owner's `gh` login, GitVersion semver (prereleases from `main`, stable from tags), a self-signed certificate, the plugin carried in the binary, and Notify by default.

| Number | Decision |
|---|---|
| D1 | Owner Choices (12/6/2026) |
| D2–D7 | Implementation choices by area: versions, release workflow, signing, release contents and install, plugin from the binary, `service check` |

### [`add-report-charts`](../../openspec/changes/archive/2026-12-06-add-report-charts/design.md)

Chart blocks in Markdown reports, drawn as our own SVG, with points inline or from live state; Mermaid moved to a follow-up change that starts with a spike.

| Number | Decision |
|---|---|
| D1 | Owner Choices (12/6/2026) |
| D2–D4, D8–D10 | Implementation choices: chart blocks, drawing, chart state, series colours, skill, docs |
| D5 | The Table Shows Every Point (Q3) |
| D6 | Line-End Labels (Q2) |
| D7 | Comments Skip Charts |

### [`keep-submitted-answers`](../../openspec/changes/archive/2026-12-06-keep-submitted-answers/design.md)

Your picks stay on the form with Submitted tags and the form is read-only until the agent replies or you press Change Answer; a new version starts from your last answer.

| Number | Decision |
|---|---|
| D1 | Owner Choices (12/6/2026) |
| D2 | Telling That the Agent Replied, Without a Schema Change (Owner, 12/6/2026) |
| D3 | A New Version Starts From Your Last Answer (Owner, 12/6/2026; Open: Plan Questions 1 and 2) |
| D3b | Carry-Over Semantics in the Page Contract (Owner, 12/6/2026) |
| D3a, D4–D9 | Implementation choices: the earlier-version route, which answer the form shows, the lock, Change Answer, submitted tags, answer summaries, docs |

### [`match-answers-by-client-id`](../../openspec/changes/archive/2026-12-06-match-answers-by-client-id/design.md)

The page read lists each answer's client id, and the browser matches its sends to saved answers by it.

| Number | Decision |
|---|---|
| D1 | The Page Read Lists Each Answer's Client Id (Owner, 12/6/2026) |
| D2 | One Used-Up Rule, by Client Id |
| D3 | The Stand-In Answer Carries Its Client Id |
| D4 | Docs |

### [`clear-staged-on-matching-reply`](../../openspec/changes/archive/2026-12-07-clear-staged-on-matching-reply/design.md)

A saved reply clears stored staged work only when it is that reply's own send.

| Number | Decision |
|---|---|
| D1 | Clear Only the Matching Send |
| D2 | The Reply's Reset Leaves Storage Alone |

### [`fix-notifier-app-id`](../../openspec/changes/archive/2026-12-07-fix-notifier-app-id/design.md)

The notifier gets a new app id, `local.agent-office.notify`, to get a fresh Notification Center entry.

| Number | Decision |
|---|---|
| D1 | A new id, `local.agent-office.notify` |
| D2 | Same bundle name and path |
| D3 | Keep the growing bundle version |

### [`fix-notifier-icon-version`](../../openspec/changes/archive/2026-12-07-fix-notifier-icon-version/design.md)

The notifier's build number becomes the commit count, and release builds that can't count fail.

| Number | Decision |
|---|---|
| D1 | Build number from the commit count |
| D2 | Fail release builds that can't count |
| D3 | No other cache reset |

### [`restructure-docs`](../../openspec/changes/archive/2026-12-09-restructure-docs/design.md)

The docs split by reader, with architecture docs written from the code, `AGENTS.md` as the agent instructions, and the 12/3/2026 design spec removed.

| Number | Decision |
|---|---|
| D1 | Full restructure |
| D2 | Architecture as a folder with an overview |
| D3 | Describe as-built, plus a decisions index |
| D4 | Delete the rollback SQL |
| D5 | Remove the design spec, carry its purpose over |
| D6 | Counted schema version is a known gap; fix in a follow-up |
| D7 | AGENTS.md is the source; CLAUDE.md imports it |
| D8 | Docs-upkeep rule plus a link check |
| D9 | Defaults stated on the decisions page |
| D10 | In-flight changes keep their text; AGENTS.md maps the moves |
| D11 | Doc tests that read the README follow the content |

### [`add-conceptual-architecture`](../../openspec/changes/archive/2026-12-10-add-conceptual-architecture/design.md)

The architecture told in neutral terms first: a concepts page, a contract per component, then how Claude Code and macOS meet each capability.

| Number | Decision |
|---|---|
| D1 | Concepts page and a bindings folder, one subfolder per component |
| D2 | "Agent host" is the term |
| D3 | A neutral "must provide" checklist; no other products named |
| D4 | Boundary status per capability, plus one design choice |
| D5 | As-built pages keep their detail |
| D6 | Neutral diagram first |
| D7 | Specs unchanged; docs only |
| D8 | Upkeep rule |
| D9 | No TL;DR headings; summary paragraphs where chosen |

### [`add-agent-host-seam`](../../openspec/changes/archive/2026-12-10-add-agent-host-seam/design.md)

The Claude Code binding moved behind an explicit seam in code, with neutral names on the wire and in storage.

| Number | Decision |
|---|---|
| D1 | One `AgentHost` trait plus a Claude Code module |
| D2 | Full rename on the wire and in storage, with a hard cut |
| D3 | Fix the liveness fail-open here: a missing records folder holds the run back |
| D4 | The binding supplies the session label rule |
| D5 | Neutral signal names |
| D6 | Names in tests and logs follow the cut |
| D7 | Shared process helpers move out of the binding, unmerged |
| D8 | What stays in the runner |
| D9 | `launchd.rs` stays the platform binding and keeps its install order |
| D10 | Help text stays word for word; comments say it in neutral terms |

### [`add-message-replies`](../../openspec/changes/archive/2026-12-10-add-message-replies/design.md)

Agents reply to a person's message or report comment, and the reply shows under it as a thread the owner can reply back to.

| Number | Decision |
|---|---|
| D1 | Replies live in their own table |
| D2 | A reply-back is a message that names its thread |
| D3 | Threads are kept until their page is deleted |
| D4 | An arrival pill, never a scroll |
| D5 | What an agent may reply to |
| D6 | Threads are one level |
| D7 | The reply route and command |
| D8 | A new event, `reply_added` |
| D9 | Delivery and `take` show the thread unchanged |
| D10 | The page read lists replies |
| D11 | Threads and the Replying To chip in the UI |
| D12 | How the pill works |
| D13 | The skill |
| D14 | Docs |
| D15 | Room for comments on any line |
| D16 | Agent replies are drawn as Markdown |
| D17 | An agent can read a thread back |
| D18 | The pill shows the oldest unseen reply first |

### [`enter-sends-message`](../../openspec/changes/archive/2026-12-11-enter-sends-message/design.md)

Enter sends from a page's message box, and Enter with a modifier adds a line.

| Number | Decision |
|---|---|
| D1 | Enter sends; Shift, Cmd, Ctrl or Option with Enter adds a line |
| D2 | Enter never adds a line, even when there is nothing to send |
| D3 | Enter while an input method is composing is left to it |
| D4 | The box adds every modified line itself, through the browser's editing |
| D5 | The key decision is a pure, unit-tested function |

### [`open-source-repo`](../../openspec/changes/archive/2026-12-11-open-source-repo/design.md)

A clean public repo: rewritten history, a licence, notices, and the repo recreated under the same name.

| Number | Decision |
|---|---|
| D1 | MIT, "Copyright (c) 2026 jedibatman" |
| D2 | Delete the old repo and recreate it under the same name |
| D3 | Tags move to the rewritten commits; old releases don't |
| D4 | `docs/reference/` and the design spec leave every commit; the It study ends |
| D5 | Replaced wording in every file of every commit |
| D6 | `origin` follows the name, guarded by a `pre-push` hook |
| D7 | Repo settings for a public repo |
| D8 | Keep every commit, so version numbers carry on |
| D9 | Back up the old repo before anything outward |
| D10 | Third-party notices are generated and checked in each release |
| D11 | The order of the outward steps |
| D12 | The tip lands as this change's pull request |
| D13 | The old clone follows the new repo, with the owner's yes |
| D14 | A new signing certificate, its key kept only in 1Password |

### [`add-self-update`](../../openspec/changes/archive/2026-12-14-add-self-update/design.md)

The installed service checks a signed update feed and installs new releases itself, guarded, with no `gh` and no account.

| Number | Decision |
|---|---|
| D1 | Owner choices: Notify by default, Install Automatically behind the owner's confirm; one public repo; a signed feed, no `gh`; no update screen until the menu bar app |
| D2 | Settings and install progress in two tables (schema 9) |
| D3 | Check over HTTPS 2 minutes after start and every 6 hours; verify the signature before reading the manifest |
| D4 | One installer for every caller; every guard runs before the swap; no rollback |
| D5 | Automatic installs wait for a quiet moment and never replace a dev build |
| D6 | The browser update routes stay as the API for the menu bar app; no screens |
| D7 | The LaunchAgent plist carries `PATH` |
| D8 | Update notifications through a second helper verb |
| D9 | `agent-office update` with `--check`, `--channel`, `--to` and `--mode` |
| D10 | Update errors get their own stable codes, status and exit codes |
| D11 | A separate `feed` job signs both channel manifests with a pinned `minisign`, in the `release` environment |

### [`switch-over-trial`](../../openspec/changes/archive/2026-12-17-switch-over-trial/design.md)

M5's cut-over and its outcome. On 12/5/2026 the owner's machine moved to agent-office one step at a time, each step read back and failures fixed forward. On 12/17/2026 the owner retired It, deciding from the evidence still available because the trial week wasn't logged as planned.

| Number | Decision |
|---|---|
| D1 | The cut-over: ten steps, each with the owner's yes and a read-back; required and optional steps; fail forward |
| D2 | The trial log and the four criteria to retire It; the reinstall gate |
| D3 | The unattended-reopen (M4) checks left for the trial |
| D4 | The decision is Retire It or Extend a Week; there is no Keep It |
| D5 | The cut-over, trial and decision are a change of their own |
| D6 | Close-out (owner, 12/17/2026): retire It; record the unrun checks as not run, the M4 ones as a Known Gap; the Work Status board stays with the cut-over session |

### [`add-menu-bar-app`](../../openspec/changes/archive/2026-12-17-add-menu-bar-app/design.md)

The service and a menu bar menu ship as one Mac app in `~/Applications`, and a self-update that can't start is put back.

| Number | Decision |
|---|---|
| D1 | Owner choices: a menu bar app, Quit stops Agent Office, the browser's Unattended switch read-only |
| D2 | One app, two LaunchAgents; the menu's job restarts only after a failed exit |
| D3 | The menu pairs over the agent socket and checks the port before sending its token |
| D4 | Service state: Running, Reconnecting, Restarting, Starting, Not Running |
| D5 | Turning on Install Automatically or Unattended Reopen asks on the Mac |
| D6 | The menu is a second face of the Owner UI |
| D7 | What the menu holds |
| D8 | Page titles cleaned before they reach the menu |
| D9 | Quit stops Agent Office; Start Service, `service start` and `service stop` bring it back |
| D10 | The browser's Unattended switch becomes read-only |
| D11 | Notification clicks go to the running menu; a click's reopen echo is ignored |
| D12 | Following a self-update: the menu relaunches when the app on disk matches the service |
| D13 | Build and tests: a Swift package with a testable library |
| D14 | One app, `Agent Office.app`, in `~/Applications`, replaced whole by a self-update |
| D15 | Start guard: put back the kept app when a new build can't start and the schema is unchanged |

### [`widen-page-column`](../../openspec/changes/archive/2026-12-17-widen-page-column/design.md)

The page column widens on large windows while text keeps today's width.

| Number | Decision |
|---|---|
| D1 | Two steps: 80 rem from 1,440 px windows, 100 rem from 1,920 px |
| D2 | Text keeps today's width; tables and code use the column |
| D3 | Separate width tokens, not one stepped token |
| D4 | What counts as text, and where the limit sits |
| D5 | The page header's buttons move to the column's right edge |
| D6 | Charts stop at `content-max` |
| D7 | Breakpoints in rem |
| D8 | The finder, previews, dialogs and narrow-window rules keep their widths |

### [`add-code-blocks`](../../openspec/changes/archive/2026-12-17-add-code-blocks/design.md)

Code and diff blocks, and syntax colouring wherever code is drawn.

| Number | Decision |
|---|---|
| D1 | Shiki on Its WebAssembly Engine |
| D2 | One Seam, One Adapter |
| D3 | `'wasm-unsafe-eval'` in `script-src` |
| D4 | Colours Through Classes in One Constructed Stylesheet |
| D5 | Colour Wherever Code Is Drawn |
| D6 | Diffs Are Patch Text, Parsed in the Browser Only |
| D7 | Unified, With a Split Toggle per File |
| D8 | Long Content Folds, and Folded Lines Stay in the DOM |
| D9 | Block Shapes and Limits |
| D10 | Sixteen Languages, Uncoloured When in Doubt |
| D11 | A Diff's Language and Whole-Run Colouring |
| D12 | Not by Colour Alone |
| D13 | GitHub's Default Themes, Recorded as an Exception |
| D14 | Loading in the Background; Reports Wait to Paint Comments |
| D15 | Anchors Don't Move |
| D16 | Every Line Is Its Own Row |
| D17 | Copy |
| D18 | Patch Parsing Rules |
| D19 | Fences |
| D20 | The WebAssembly Ships Inside a JavaScript Chunk |
| D21 | Highlighting on the Main Thread |
| D22 | One Content-Block List in the UI |
| D23 | One Change, Groups Reviewed One by One |
| D24 | Docs |
| D25 | Components Built Into a Package's Files Are Listed by Hand |

### [`fix-question-page-width`](../../openspec/changes/archive/2026-12-17-fix-question-page-width/design.md)

Boxes span the page column on wide windows.

| Number | Decision |
|---|---|
| D1 | Every Box Spans the Column; Text Inside Keeps 64 rem |
| D2 | Edit Text Sits on the Draft Title Row |
| D3 | A Markdown Rule Spans Its Box |
| D4 | How Text Inside a Box Stops at 64 rem |

### [`add-comment-popover`](../../openspec/changes/archive/2026-12-17-add-comment-popover/design.md)

Comments on reports start at the selection, are written in place and live behind their highlights; part 1 of comments on any line.

| Number | Decision |
|---|---|
| D1 | Two Changes, Reports First (Owner, 12/17/2026) |
| D2 | The Comment Control Appears Once the Selection Is Finished (Owner, 12/17/2026) |
| D3 | The Control Opens Into a Compact Box in Place (Owner, 12/17/2026) |
| D4 | Comment Now, Room for Ask (Owner, 12/17/2026; Layout by Planning) |
| D5 | Threads Live Behind Their Highlight (Owner, 12/17/2026) |
| D6 | A Thread Stops Waiting When the Agent Replies (Owner, 12/17/2026; Reply-Back Rule by Planning) |
| D7 | Highlight Markers (Owner, 12/17/2026; Mechanism by Planning) |
| D8 | A Comments Index Replaces Comment Threads in the Message List (Owner, 12/17/2026) |
| D9 | Delivery States From What the Browser Already Knows (Owner, 12/17/2026; Mapping by Planning) |
| D10 | Reach: Every Page Type, Agent-Written Text Only (Owner, 12/17/2026; Carried) |
| D11 | Anchor: Item, Part, Offsets, Quote and Code Location (Owner, 12/17/2026; Carried) |
| D12 | Versions: Carry Forward or Mark Outdated (Owner, 12/17/2026; Carried) |
| D13 | Comments Never Block Submit (Owner, 12/17/2026) |
| D14 | Unattended Reopen (Owner, 12/17/2026; Carried) |
| D15 | Narrow Windows and Keyboard (Owner, 12/17/2026) |
| D16 | Starting a Comment From the Keyboard: Caret Browsing (Owner, 12/17/2026) |
| D17 | The Comment Layer: Beside the Report, Never in It (Planning, 12/17/2026) |
| D18 | Hover by Range Rectangles (Planning, 12/17/2026) |
| D19 | Placement: Top-Layer Popovers in Page Coordinates (Planning, 12/17/2026) |
| D20 | Highlights and Their Styles (Planning, 12/17/2026) |
| D21 | Replying in the Card (Planning; Owner at Plan Approval, 12/17/2026) |
| D22 | The Pill and the Unseen Dot Share One Rule (Planning, 12/17/2026) |
| D23 | Pending Comments Paint at Once (Planning, 12/17/2026) |
| D24 | Timings and Sizes (Planning, 12/17/2026) |
| D25 | Comments Without a Highlight (Planning, 12/17/2026) |
| D26 | Docs (Planning, 12/17/2026) |
| D27 | One Change, Groups Reviewed One by One; Tier T2 (Planning, 12/17/2026) |
| D28 | Escape Closes One Surface at a Time (Planning, 12/17/2026) |
| D29 | What Screen Readers Hear (Planning, 12/17/2026) |

### [`spike-session-push`](../../openspec/changes/archive/2026-12-21-spike-session-push/design.md)

A spike on waking a session by messaging its Claude Code inbox; its outcome is record [0002](0002-wake-by-session-push.md).

| Number | Decision |
|---|---|
| D1 | A Throwaway Harness (Owner, 12/21/2026) |
| D2 | No asyncRewake Fallback (Superseded, 12/21/2026) |
| D3 | The Inbox Is the Subject (Reversed, 12/21/2026) |
| D4 | Each Use Case Works or Doesn't (Owner, 12/21/2026) |
| D5 | Test Sessions (Owner, 12/21/2026) |
| D6 | No Long-Idle Check (Owner, 12/21/2026) |
| D7 | Direct Push, With Surgical Reconnect as the Fallback (Owner, 12/21/2026; Amended by D10) |
| D8 | The Listening Display Is Its Own Change (Owner, 12/21/2026) |
| D9 | Learning the Format, and a Held Message (Owner, 12/21/2026) |
| D10 | Support Both Routes (Owner, 12/21/2026) |

### [`add-open-in-claude`](../../openspec/changes/archive/2026-12-21-add-open-in-claude/design.md)

A control that opens the Claude desktop session owning a page.

| Number | Decision |
|---|---|
| D1 | On a Page, the Control Sits on the Made-By Line (Owner, 12/21/2026) |
| D2 | In the Lists, an Icon in Every Row (Owner, 12/21/2026) |
| D3 | The Service Opens the Session (Owner, 12/21/2026) |
| D4 | No Control Without a Link (Owner, 12/21/2026) |
| D5 | The Store Keeps a Neutral Host Reference (Planning, 12/21/2026) |
| D6 | The Binding Makes the Link, the Browser Gets a Label (Planning, 12/21/2026) |
| D7 | The Route Takes a Page, Never an Address (Planning, 12/21/2026) |
| D8 | One Launcher (Planning, 12/21/2026) |
| D9 | After a Clear, the Control Opens the Same Desktop Session (Planning, Shown to the Owner 12/21/2026) |
| D10 | Words and Behaviour (Planning, 12/21/2026) |

### [`add-option-mockups`](../../openspec/changes/archive/2026-12-22-add-option-mockups/design.md)

Images that agents attach to options, asks and an image block, stored by content and compared in a full-size view.

| Number | Decision |
|---|---|
| D1 | Images Now, a Locked Frame Later (Owner, 12/17/2026) |
| D2 | Three Attach Points (Owner, 12/17/2026) |
| D3 | Compare in Place, Enlarge to Step and Pick (Owner, 12/17/2026) |
| D4 | Up to Four Labelled Frames (Owner, 12/17/2026) |
| D5 | Limits and Retention (Owner, 12/17/2026) |
| D6 | Before Comments Everywhere; Anchors Skip Images (Owner, 12/17/2026) |
| D7 | Pixels on a Canvas; If the Spike Fails, Stop and Ask (Owner, 12/17/2026) |
| D8 | One Store of Images by Content, Uses per Kept Version (Planning, 12/17/2026) |
| D9 | The Frame Shape (Planning, 12/17/2026) |
| D10 | Upload Before Publish: `POST /assets` and `agent-office asset add` (Planning, 12/17/2026) |
| D11 | Publish Checks References, Budget and Orphans in Its Own Transaction (Planning, 12/17/2026) |
| D12 | Sniffing by Hand, No New Crate (Planning, 12/17/2026) |
| D13 | No Cap on Pending Uploads (Owner, 12/17/2026) |
| D14 | Delete and Prune Remove Unused Images at Once (Owner, 12/17/2026) |
| D15 | Migration 11 (Planning, 12/17/2026; Renumbered 12/22/2026) |
| D16 | The Serve Route Is Page-Scoped and `no-store` (Planning, 12/17/2026) |
| D17 | Fetch Once, Decode at Drawn Size, Release on Leave (Planning, 12/17/2026) |
| D18 | The Full-Size View (Planning, 12/17/2026) |
| D19 | The Thumbnail Is the Button (Planning, 12/17/2026) |
| D20 | Previews Draw an Icon (Owner D5; Details by Planning, 12/17/2026) |
| D21 | The Skill (Owner Need, 12/17/2026) |
| D22 | Docs (12/17/2026) |
| D23 | One Change, Groups Reviewed One by One, T3 Branch (Planning, 12/17/2026) |

### [`add-issue-parity`](../../openspec/changes/archive/2026-12-23-add-issue-parity/design.md)

How GitHub issues relate to OpenSpec changes and the roadmap, and the forms and template that start them.

| Number | Decision |
|---|---|
| D1 | Issues Are the Public Front Door and Show Their Own Status; the Roadmap Stays the Full List of Work (Owner, 12/23/2026) |
| D2 | Two Issue Forms, Bug Report and Request, and No Blank Issues; Fixed File Names and Field Ids (Owner, 12/23/2026) |
| D3 | Broad Areas, Mapped to Capabilities in the Docs (Owner, 12/23/2026) |
| D4 | Links Run Both Ways, by Convention, With No Automation (Owner, 12/23/2026) |
| D5 | A Pull Request Template With One Set of Headings (Owner, 12/23/2026) |
| D6 | A Unit Test Keeps Them in Step (Owner, 12/23/2026) |
| D7 | No Issues for Existing Roadmap Rows (Owner, 12/23/2026) |
| D8 | The Merge Cuts a Release, and That's Accepted (Owner, 12/23/2026) |
| D9 | Reporting From Agent Office Is Its Own Change (Owner, 12/23/2026) |

### [`add-session-reconnect`](../../openspec/changes/archive/2026-12-23-add-session-reconnect/design.md)

How sessions that stopped listening for answers are found, messaged and reported.

| Number | Decision |
|---|---|
| D1 | You Start It (Owner, 12/23/2026) |
| D2 | Any Open Page or Undelivered Answer (Owner, 12/23/2026) |
| D3 | List What Isn't Running, Don't Start It (Owner, 12/23/2026) |
| D4 | The Service Decides Who Is Quiet, the App Who Is Running (Planning, 12/23/2026) |
| D5 | A Command With One Job (Planning, 12/23/2026) |
| D6 | Two Reads, 5 s Apart (Planning, 12/23/2026) |
| D7 | A Shared Desktop Id Goes to the Latest Session (Planning, 12/23/2026) |
| D8 | The Command Writes the Message (Planning, 12/23/2026) |
| D9 | No Lock Between Two Reconnects (Planning, 12/23/2026) |
| D10 | Success Is a Session That Left the List (Planning, 12/23/2026) |

### [`fix-narrow-nav`](../../openspec/changes/archive/2026-12-23-fix-narrow-nav/design.md)

How the top bar, page header and page list fit windows from 320 px wide.

| Number | Decision |
|---|---|
| D1 | Icon-Only Nav Links When the Labels Don't Fit (Owner, 12/23/2026) |
| D2 | An Icon-Only Link Shows Its Label in a Tooltip |
| D3 | Three Measured Breakpoints, and the Status Goes First |
| D4 | The Page Header Stacks Below 40 Rem (Owner, 12/23/2026) |
| D5 | The Overflow Test Covers Every Top-Level View, and Can't Be Fooled by Clipping |
| D6 | The Reconnecting Status Shows as an Icon Below 49 Rem (Owner, 12/23/2026) |
| D7 | Below 48 Rem a Page List Row Stacks (Owner, 12/23/2026) |

### [`fix-deleted-page-still-listed`](../../openspec/changes/archive/2026-12-23-fix-deleted-page-still-listed/design.md)

Why a page deleted from its header could show on the list, and how it leaves at once.

| Number | Decision |
|---|---|
| D1 | The Deleted Page Is Never on the List You Land On (Owner, 12/23/2026) |
| D2 | The Tab Drops the Page From Its Own Copy of the List When the Service Confirms |
| D3 | A Listing Read From Before the Delete Can't Bring the Page Back |

### [`add-comments-everywhere`](../../openspec/changes/archive/2026-12-23-add-comments-everywhere/design.md)

Comments and Asks on every page type: where they start, what they are on, how they follow a page's versions, and what an agent may do because of one; part 2 of comments on any line.

| Number | Decision |
|---|---|
| D1 | Three Changes (Owner, 12/23/2026) |
| D2 | Ask Means Answer Me, Change Nothing (Owner, 12/23/2026) |
| D3 | Icons Inside the Card, and the Rest Still Picks (Owner, 12/23/2026) |
| D4 | A Comment Carries While Its Quote Is Still There (Owner, 12/23/2026; Amends D12 of 12/17/2026) |
| D5 | Outdated: a Marker on the Item, and the List (Owner, 12/23/2026) |
| D6 | Live Text: Steps, Results and Summaries (Owner, 12/23/2026) |
| D7 | Which Comments Start an Unattended Run (Owner, 12/23/2026; Amends D14 of 12/17/2026) |
| D8 | The Pill, From Ask to Answer (Owner, 12/23/2026) |
| D9 | Drafts Open as Text (Owner, 12/23/2026) |
| D10 | Either Side Resolves (Owner, 12/23/2026) |
| D11 | The Anchor |
| D12 | What the Service Checks |
| D13 | Threads, Reply and Retention |
| D14 | Run Starters |
| D15 | One Comment Surface, Moved Out of the Report |
| D16 | Text Is Marked, Never Guessed |
| D17 | Where a Thread Sits |
| D18 | Markers on Items |
| D19 | Clicks on Highlighted Words |
| D20 | Repainting |
| D21 | Keyboard |
| D22 | The Ask Pill |
| D23 | What the Agent Is Told |
| D24 | Comments Don't Touch the Form |

### [`add-listening-display`](../../openspec/changes/archive/2026-12-23-add-listening-display/design.md)

How a page and the lists show that nothing would tell a session about your answer, and when one is stuck.

| Number | Decision |
|---|---|
| D1 | The Agent Icon Changes (Owner, 12/23/2026) |
| D2 | Only an Idle Session Can Read Not Listening (Owner, 12/23/2026) |
| D3 | The Service Gives a Time, the Browser Applies the Delay (Planning, 12/23/2026) |
| D4 | Ten Seconds, Counted From the Later of Two Moments (Planning, 12/23/2026) |
| D5 | After a Restart, the Time Starts at the Service's Start (Planning, 12/23/2026) |
| D6 | An Event Outside a Commit, for This Alone (Planning, 12/23/2026) |
| D7 | In Lists, a Closed Page Is Marked Only When an Answer Is Stuck (Owner, 12/23/2026) |
| D8 | One Component Draws the Mark (Planning, 12/23/2026) |
| D9 | A Yellow Warning Marks a Stuck Answer (Owner, 12/23/2026) |

### [`keep-menu-open-on-check`](../../openspec/changes/archive/2026-12-23-keep-menu-open-on-check/design.md)

How Check Now leaves the menu bar menu open and shows its result there.

| Number | Decision |
|---|---|
| D1 | Agent Office Draws Check Now (Owner, 12/23/2026) |
| D2 | One Line Under Check Now That Becomes Install (Owner, 12/23/2026) |
| D3 | Title Case for Every Short Label (Owner, 12/23/2026) |
| D4 | The Design Rule for Drawn Items (Owner, 12/23/2026) |
| D5 | What a Check Remembers |
| D6 | Check Now's Badge |
| D7 | The Menu Is Edited in Place |
| D8 | VoiceOver Sees One Item |
| D9 | Sizes on Older macOS |

### [`fix-lost-draft-edits`](../../openspec/changes/archive/2026-12-24-fix-lost-draft-edits/design.md)

How your edits to a draft are kept when an agent's new version rewrites it.

| Number | Decision |
|---|---|
| D1 | A Tab on the Draft (Owner, 12/24/2026) |
| D2 | Kept Until You Submit (Owner, 12/24/2026) |
| D3 | Restore Swaps the Two Texts (Owner, 12/24/2026) |
| D4 | Their Own Storage Record |
| D5 | Edits Are Added and Taken Out, Never Written Whole |
| D6 | The Verdict Is on the Draft Tab |
| D7 | Newest Version First, With the Edit's First Words |
| D8 | A Submit Marks the Edits on Offer |
| D9 | The Same Text Is Kept Once per Draft |

### [`add-edited-tag`](../../openspec/changes/archive/2026-12-24-add-edited-tag/design.md)

When a draft card says its text is yours.

| Number | Decision |
|---|---|
| D1 | An Outlined Edited Tag After the Target Tag (Owner, 12/23/2026) |
| D2 | Shown Whenever the Text Differs From the Agent's |
| D3 | It Stays While Earlier Edits Is Open |

### [`fix-stable-release-flow`](../../openspec/changes/archive/2026-12-24-fix-stable-release-flow/design.md)

How a pushed tag becomes a stable release that is tested, has written notes and never replaces newer code.

| Number | Decision |
|---|---|
| D1 | Put the Tagged Commit on a Local `main` |
| D2 | A Workflow of Its Own for the Tests |
| D3 | Stable Releases Only |
| D4 | Missing or Blank Notes Don't Stop a Release |
| D5 | The Notes Live in `docs/releases/` |
| D6 | Never Release Older Code Over Newer |

### [`simplify-comment-threads`](../../openspec/changes/archive/2026-12-28-simplify-comment-threads/design.md)

One way to comment, and threads that are easier to close and to read.

| Number | Decision |
|---|---|
| D1 | One Comment Button; the Agent Reads a Question From Its Words (Owner, 12/28/2026) |
| D2 | Threads 26, 44 or 52 rem Wide, by the Window's Width (Owner, 12/28/2026) |
| D3 | A Close Button That Stays in View, and Closing by a Click Outside; Dragging Later (Owner, 12/28/2026) |
| D4 | Only the Browser Stops Offering Ask |
| D5 | The Whole Top Line Is Sticky, in the Card and in the Sheet |
| D6 | What a Click Outside Is |
| D7 | A Compose Box Closes on a Click Outside Only While It Is Blank |
| D8 | The Hover Card Is as Wide as the Pinned One |
| D9 | One Icon Needs Less Room |

### [`rewriting-state-and-sent-threads`](../../openspec/changes/archive/2026-12-28-rewriting-state-and-sent-threads/design.md)

A page an agent is rewriting says so and can't be submitted, and a sent comment's thread stays open.

| Number | Decision |
|---|---|
| D1 | The Thread Stays in View After Send (Owner, 12/28/2026) |
| D2 | A Click Elsewhere Closes It, as for Any Thread (Owner, 12/28/2026) |
| D3 | A Page Being Rewritten Is Greyed, With a Banner Over It (Owner, 12/28/2026) |
| D4 | In the Lists It Is a Tag, Not a Section (Owner, 12/28/2026) |
| D5 | It Stays Locked Until Its Agent Acts; No Unlock Button (Owner, 12/28/2026) |
| D6 | How and Where a Sent Thread Opens |
| D7 | Where Focus Goes After Send; the Sheet in a Narrow Window (Sheet: Owner, 12/28/2026) |
| D8 | Read Means in Sight, for Every Comment |
| D9 | `rewriting` Is a Boolean in Live State |
| D10 | The Service Refuses a Submit, Not Only the Browser |
| D11 | The Lock Is Not `closed`; Unsent Work Is Kept, Across Tabs Too |
| D12 | The Status Line Moves Into the Banner |
| D13 | A Plain Comment May Start an Unattended Run on Such a Page |
| D14 | When an Agent Rewrites: Would a Submit Still Be Any Use? (Owner, 12/28/2026; Widened by `keep-skill-current` D9) |
| D15 | A Submit Taken While Rewriting Is Not a Yes |
| D16 | No Page Is Left Locked by a Turn That Ended |

### [`keep-skill-current`](../../openspec/changes/archive/2026-12-29-keep-skill-current/design.md)

How a running session learns that the skill has changed, and when a page is marked Rewriting.

| Number | Decision |
|---|---|
| D1 | Fix Both: the Rule and the Old Copies (Owner, 12/29/2026) |
| D2 | A Simple, Local, General Rule (Owner, 12/29/2026) |
| D3 | The Hook Says It, Not Only the Skill |
| D4 | The Version Comes From the Skill's Text |
| D5 | The Hook Reads the Version From the Installed Skill |
| D6 | Nothing Is Stored |
| D7 | It Goes With Deliveries and SessionStart |
| D8 | Load Once |
| D9 | Rewriting: Would You Act on Any of a Submit That Came Now? |
| D10 | Closed Means Done |
| D11 | A Turn May End Locked Only While a Background Task Runs |
| D12 | Reviews Come Before Publishing |
| D13 | `status` Never Says "Working on It" on a Waiting Page |

### [`require-recommendation-reasons`](../../openspec/changes/archive/2026-12-30-require-recommendation-reasons/design.md)

How an agent is made to say why it recommends an option.

| Number | Decision |
|---|---|
| D1 | Both Layers: the Service and a Global Rule (Owner, 12/30/2026) |
| D2 | A Field of Its Own on the Option: `why` |
| D3 | Checked at Publish Only |
| D4 | An Error of Its Own That Says What to Do: `missing_why` |
| D5 | Only a Recommended Option Takes a `why` |
| D6 | No Check of Length or Wording |
| D7 | A Proposed Change's `reason` Stays Optional |
| D8 | The Reason Sits Under the Summary, Above Pros and Cons |

### [`keep-threads-beside-their-words`](../../openspec/changes/archive/2026-12-30-keep-threads-beside-their-words/design.md)

How an open thread or compose box follows the page when it changes.

| Number | Decision |
|---|---|
| D1 | It Moves as Far as What It Is On Moves |
| D2 | What You Could See Stays in the Window |
| D3 | The Scroll Before the Change Is Remembered; the Browser's Own Scrolling Isn't Taken for Yours |
| D4 | The Same for the Compose Box, the Hover Card and the Comment Control |
| D5 | Any Change in the Article's Size Counts |

### [`run-suites-on-pull-requests`](../../openspec/changes/archive/2026-12-30-run-suites-on-pull-requests/design.md)

How the test suites run on Linux for every pull request, and which files always get the full review. The owner's four answers of 12/30/2026 (advisory first, the Mac's own same-user check, the short list of sensitive paths, docs included) are under Owner's Decisions there.

| Number | Decision |
|---|---|
| D1 | A Workflow of Its Own |
| D2 | One Job, and Every Step Runs |
| D3 | No Path Filter on the Trigger |
| D4 | A Guard That Allows Only What It Knows |
| D5 | Linux Code Is for Tests, and Small |
| D6 | The Linux `is_held` Tries a Shared Lock for an Instant |
| D7 | Ignore Ten Tests on Linux, Don't Rewrite Them |
| D8 | Roboto as the Runner's Default Font |
| D9 | The Reconnect Test Checks the Words |
| D10 | No Caches |

### [`add-rendered-diff`](../../openspec/changes/archive/2026-12-31-add-rendered-diff/design.md)

How a Markdown file in a diff is drawn as a formatted document with its changes marked, and how comments stay on the patch's own text in both views.

| Number | Decision |
|---|---|
| D1 | The Document With Its Changes Marked (Owner) |
| D2 | Comments Work in Rendered in This Change (Owner) |
| D3 | Markdown Files Only, Each File Its Own Toggle, Starting as the Diff |
| D4 | The Rows Stay, Hidden |
| D5 | Every Drawn Leaf Knows Its Place in the Patch |
| D6 | A Selection Is Moved Onto the Rows Before Anything Reads It |
| D7 | A Comment Is Painted Where the Reader Is |
| D8 | Blocks Are Matched by Content, Then Words |
| D9 | A Word Is Its Text and Its Formatting |
| D10 | Limits |
| D11 | Front Matter Draws as Code |
| D12 | New and Deleted Files Draw Clean |
| D13 | Not by Colour Alone |
| D14 | Split Is Two Columns in One Grid |
| D15 | One Mapping From Tokens to Elements |

### [`reload-after-update`](../../openspec/changes/archive/2026-12-31-reload-after-update/design.md)

How an open tab notices that its web app was replaced, when it reloads itself, and why the top bar stays in view. The owner's three picks of 12/31/2026 are under Owner's Answers there.

| Number | Decision |
|---|---|
| D1 | The Tab Compares Asset Names; the Service Says Nothing New |
| D2 | The Top Bar Stays in View, With the Message Under It (Owner) |
| D3 | Reload on Going to Another Screen (Owner) |
| D4 | In the Background, Only When the Tab Holds Nothing (Owner) |
| D5 | What No Event Shows Registers a Hold |
| D6 | Once per Web App |
| D7 | Only While the Stream Is Up |
| D8 | Judged at Three Moments, Not Continuously |
| D9 | A Tab Forgets a Page That Is Gone (Owner) |

### [`separate-yes-no-from-choices`](../../openspec/changes/archive/2026-12-31-separate-yes-no-from-choices/design.md)

Which decision cards are a yes or no and which are a choice, and how each shows what the agent recommends. D1, D3 and D7 are the owner's picks of 12/31/2026.

| Number | Decision |
|---|---|
| D1 | Two Kinds of Card on One Page |
| D2 | A Yes-or-No Card Needs `reason` and `ifRejected` |
| D3 | No Defer on New Cards |
| D4 | A Choice Card's `choices` Are Objects |
| D5 | An Agent That Advises Against Something Uses a Choice Card |
| D6 | `confirmOnly` on the Page Keeps Plain Buttons for Confirming Facts |
| D7 | A Draft Takes `recommend`: Approve or Skip |
| D8 | Checked at Publish Only |
| D9 | Old and New Cards Are Told Apart by Their Data |
| D10 | The Answer Keeps Its Shape |
| D11 | One Error, `unclear_choice`, 422 |
| D12 | The Mark Sits Inside the Button |
| D13 | The `choices` Comment Part |

### [`serve-several-agent-hosts`](../../openspec/changes/archive/2026-12-31-serve-several-agent-hosts/design.md)

How one service serves several agent hosts: where a session's host is stored, who sets it, and what happens when a build doesn't know it.

| Number | Decision |
|---|---|
| D1 | The Host Is a Column on `sessions`, and the Session Id Stays the Only Key |
| D2 | Existing Rows Become `claude-code`, in the Migration |
| D3 | A Signal Always Sets the Host; a Publish Only While No Signal Has Been Heard |
| D4 | The Wire Field Is Optional and Means `claude-code` When Missing |
| D5 | An Unknown Host Is Stored, Not Refused |
| D6 | A Host Program That Isn't Installed Is Not an Error |
| D7 | Two Traits |
| D8 | The Lists Are Fixed at Build Time |
| D9 | Migration 0012 Also Adds `woken_ms`, `interrupted` and `outer_session` |
| D10 | The Host Id Is a Checked Type, `HostId` |
| D11 | The Contract Page Is Rewritten Before Codex's Binding |
| D12 | Pages Stay With Sessions, Not With Topics |
| D13 | No JSON Field for Each Host's Own Data |
| D14 | A Signal That Changes the Host Drops the Stored Host Reference |
| D15 | A Run Doesn't Store Its Host |
| D16 | This Change Is Released by Itself, Before the Next One (Owner) |

### [`change-page-type`](../../openspec/changes/archive/2026-12-31-change-page-type/design.md)

How a page becomes another type at the same address: who may do it, what stays, what starts empty, and what an open tab says.

| Number | Decision |
|---|---|
| D1 | Same Address, New Type (Owner) |
| D2 | Only the Owning Session Changes a Type |
| D3 | The Type Is Stored on Each Version and Each Answer |
| D4 | A Type Change Empties the Live State |
| D5 | The Refusal Is `type_change_refused`, 409 |
| D6 | `publish` Prints `changed_type_from` |
| D7 | Staged Work Records Its Type |
| D8 | Work of Another Type Is Taken Apart, Never Carried (Owner) |
| D9 | Kept Text Lives With the Earlier Edits |
| D10 | Labels Come From the Old Version's Data |
| D11 | Kept Text Is a Panel Above the Form (Owner) |
| D12 | An Open Tab Says So and Holds Submit |
| D13 | What a Submit Refused Because the Page Changed Type First Says |
| D14 | Earlier Answers Are Drawn by Their Own Type |
| D15 | A Report's Comments Need Its Body |

### [`ask-on-pages`](../../openspec/changes/archive/2026-12-31-ask-on-pages/design.md)

How a setting keeps agents' questions on pages: what it refuses, who switches it, and what happens when it can't be read.

| Number | Decision |
|---|---|
| D1 | It Covers Both Tools (Owner) |
| D2 | It Starts Off (Owner) |
| D3 | The Menu Switches It, and Settings Shows It |
| D4 | No Agent Route or Command Changes It |
| D5 | It Fails Open |
| D6 | Which Tools Ask Is a Fact About Claude Code, so It Lives in `host/claude_code/` |
| D7 | The End-of-Turn Box Is Refused Only When It Asks |
| D8 | A Table Keyed by Name, `settings`, Not Another One-Row Table |
| D9 | Its Own Event, `AskOnPagesChanged {on}` |
| D10 | Nothing in a Session Nobody Attends |
| D11 | A Subagent's Question Is Refused Too |
| D12 | SessionStart Reads the Setting Last, in at Most 1 s or the Time Left |
| D13 | SessionStart Says So Too (Owner) |

### [`add-cover-frame`](../../openspec/changes/archive/2026-12-31-add-cover-frame/design.md)

How a mock-up's pictures are listed in order while the card shows the most useful one.

| Number | Decision |
|---|---|
| D1 | The Mark Is `"cover": true` on a Frame (Owner) |
| D2 | The Full-Size View Opens on the First Frame (Owner) |
| D3 | The Card Names a Marked Cover (Owner) |
| D4 | An `image` Block Takes No Cover (Owner) |
| D5 | Order and Cover Are No Change (Owner) |
| D6 | The Skill Says It Once |

### [`add-codex-answers-and-waking`](../../openspec/changes/archive/2027-01-02-add-codex-answers-and-waking/design.md)

How a Codex session gets its answers and is woken: what wakes it and how often, which session a command acts for, and how its plugins and skill are made.

| Number | Decision |
|---|---|
| D1 | Hooks Deliver and `codex queue` Wakes (Owner) |
| D2 | The Session Id Is `CODEX_SESSION_ID`, Then `CODEX_THREAD_ID` |
| D3 | With Two Hosts' Variables, the Hooks' Record Says Which Session Is Inside (Owner) |
| D4 | Hooks Never Guess |
| D5 | The Hook Code Is Shared |
| D6 | A Helper Agent's Hooks Keep the Turn as It Is |
| D7 | The Wake Uses the Stored Turn, Without the 30-Minute Rule |
| D8 | A Mark on Each Answer Limits the Wakes, and One Time Per Session Spaces Them |
| D9 | A Closed Session Is Left Alone, and Looked at Again Every 30 s While It Has Answers Held |
| D10 | "Can't Tell" Means No Wake |
| D11 | Two Plugins, in a Marketplace of Their Own |
| D12 | One Source for the Skill, With Each Host's Parts Filled in When Its Plugin Is Written (Owner) |
| D13 | Waking Is Always On, With No Switch (Owner) |
| D14 | An Open Codex Session Reads "Idle" and a Closed One "Idle, Not Listening" |
| D15 | Each Host's Skill Has Its Own Version, and Codex's Hooks Don't Name Theirs Yet |
| D16 | An Interrupted Turn Is Over, and Isn't Woken |
| D17 | The Hooks Plugin Has Six Events, and the Others Are Left Out on Purpose |
| D18 | In Codex, `take` Refuses to Print More Than Codex Shows |
| D19 | One Loop Wakes the Sessions of Every Host the Service Can Wake |
| D20 | Whether a Session Can Be Reached Is Its Host's Answer, Given in One Place |
| D21 | The Hooks Go on Carrying Answers |
| D22 | A Closed Session Isn't Reopened by Its Own Answers |
| D23 | No MCP at the Center, and the Service Doesn't Run the Agents |
| D24 | Keep Questions on Pages Works in Codex Too, from the Start (Owner) |
