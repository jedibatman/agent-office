# Agent Office Roadmap

M0–M4, the UX milestone, their follow-ups, the docs restructure, the concept-first architecture docs, the agent-host seam in code and replies on messages are done and archived. Open now: the M5 trial week and M6's self-update. Planned: the rest of the owner's requests of 12/10/2026 (code and diff blocks, comments on any line, recovery after an agent-host restart, fewer browser tabs), named migrations, Mermaid diagrams in reports, and the next steps of open-ended pages. This page is the one place status lives; each piece of work is an OpenSpec change in [`openspec/changes/`](../openspec/changes/), specs in force are in [`openspec/specs/`](../openspec/specs/), and how the system works is in [`architecture/`](architecture/).

## In Progress and Planned

| Work | OpenSpec Change | Status | Depends On |
|---|---|---|---|
| M5 Switch over: trial week | [`switch-over-trial`](../openspec/changes/switch-over-trial/) | In progress (records kept on the `docs/switch-over-trial` branch) | `switch-over` (done) |
| M6 Self-update | [`add-self-update`](../openspec/changes/add-self-update/) | Not started | `add-release-builds` (done); `add-agent-host-seam` (done: its module layout); migrations 7 and 8 are taken (`add-agent-host-seam`, `add-message-replies`), so its migration takes the next free number ([storage.md](architecture/storage.md#schema-version-and-the-concurrent-branch-hazard)) |
| Code and diff blocks | Not yet proposed | Requested ([owner requests](#owner-requests-12102026), 2): syntax colouring and diffs | Block pages |
| Comments on any line | Not yet proposed | Requested ([owner requests](#owner-requests-12102026), 3): every page type, code lines included | Replies on messages (done); code and diff blocks |
| Recovery after an agent-host restart | Not yet proposed | Requested ([owner requests](#owner-requests-12102026), 4): starts with a hands-on restart check | None |
| Fewer browser tabs | Not yet proposed | Parked ([owner requests](#owner-requests-12102026), 5) | None |
| Named migrations | Not yet proposed | Planned | None (decided in `restructure-docs` D6) |
| Report diagrams (Mermaid) | Not yet proposed | Planned: starts with a spike under the real CSP | Report charts |
| Open-ended pages 2: mixed pages | Not yet proposed | Planned: columns, tabs, chart and stat blocks (code blocks moved to their own row) | Block pages; report charts |
| Open-ended pages 3: visual mock-ups | Not yet proposed | Planned: a diagram or sketch block drawn by our code, with the Mermaid spike | Block pages |
| Open-ended pages 4: interactive pages | Not yet proposed | Planned: content computed from input values; blocks fed from live state | Mixed pages |

## Direction

**Open-ended pages (owner, 12/6/2026).** Agents should get more open-ended ways to shape pages, not only fixed page types and chart shapes. On the design page `open-ended-pages` the owner picked Building Blocks: agents compose pages from a catalogue of blocks our UI draws, with no change to the CSP. Richer agent HTML and sandboxed agent code were passed over; sandboxed code stays out unless a real need appears that blocks can't meet. Block pages were the first step; `add-block-pages`'s design (D12) lists where the catalogue goes next, and the open-ended rows above follow it.

**Long-range ideas** (from the approved design of 12/3/2026; none planned yet):

1. Pages that agents write themselves, in a sandbox on their own origin (see the open-ended direction above, which prefers blocks).
2. Phone access over the local network.
3. Other agent apps, starting with Codex through its app-server. Nothing should block them.
4. An adapter for MCP Apps and elicitation.

### Owner Requests (12/10/2026)

Gathered in one conversation, after a week of daily use. Each item records the friction in the owner's terms and what would remove it; none is designed yet. The numbers are the agreed order. Items 1 to 3 share one missing piece: a reply tied to the message or comment it answers.

1. **Replies on messages.** The owner sends a message from the box at the bottom of a page, but the agent can answer only through the page's status, result or a new version, all drawn at the top, or in chat. Finding the answer means scrolling back up and scanning, every time. Wanted: the agent replies to that message, and the reply shows under it, as a thread. A reply that arrives while the owner is elsewhere on the page gets a note that links to it, and the page never scrolls on its own. The status line stays for "working on it". The skill tells agents to answer in the thread. Done in [`add-message-replies`](../openspec/changes/archive/2026-12-10-add-message-replies/).
2. **Code and diff blocks.** Code has never been shown in a useful way: a code block in a report is plain monospace text, and there is no diff view, so agents describe changes in prose or link out. Wanted: a code block (language plus source, with syntax colouring and line numbers) and a diff block (a unified diff drawn file by file, added and removed lines marked, syntax colouring on top, context folded). Colouring also applies to code blocks in Markdown reports. Constraint: the CSP refuses inline styles, so the highlighter must mark tokens with classes. This item takes code blocks out of mixed pages.
3. **Comments on any line.** Reading a page, the owner hits a line they don't understand or want to address, and there is no way to raise it on the spot: comments work only on report pages, so on options, decisions, plan, draft and blocks pages they must either work through the whole page to submit, or switch to the agent's chat and describe where the line is. That switch is a tax. Wanted: select any text on any page type, or a line of code or a diff, and comment or ask; the comment reaches the agent at once without submitting the form, and the answer comes back as a reply under it (item 1). It comes after item 2 so that comments anchor to "file, line" from the start. The look of threads and highlights is a UI choice and gets a mock-up page.
4. **Recovery after an agent-host restart.** When the agent host restarts (today the Claude Code desktop app), it isn't known whether and how sessions pick their pages back up. Known: answers stay held and aren't lost; the background `wait` dies with the session, so nothing wakes it; on reopen, SessionStart reports the held count and the wait advice but delivers nothing; unattended reopen covers only pages that asked for it, runs out of the app's sight, and risks forking the transcript if the owner reopens the session during a run. Unknown: whether the desktop app keeps the session id across a restart, whether SessionStart fires when it reattaches, and how the Liveness Check reads desktop sessions (a missing session-records folder now holds a run back, from `add-agent-host-seam`). Starts with a restart check the owner runs by hand, since restarting the app ends the session running it; the fix is designed from what that shows.
5. **Fewer browser tabs (parked).** Every page link clicked in chat opens a new tab, because the link is a plain URL the OS hands to the browser. The owner ranked this below items 1 to 4. Options found, cheapest first: work from one tab using Waiting on You and the toasts; install the UI as a Chrome app whose manifest reuses an open window (Chrome-family only, and whether links from other apps are captured needs a test); let tabs coordinate over the existing `BroadcastChannel` so older tabs step aside (any browser, but a page can't bring its own tab forward); or route links through the service, which finds and focuses the open tab with AppleScript (macOS only; the cross-platform version is a browser extension). Preferred: the Chrome app, else coordinating tabs, which work on every platform; tab focusing would be a Platform capability that falls back to a new tab.

## Done

Every archived change, oldest first. Each folder holds its proposal, design, tasks and the spec changes it made.

- **M1 Core service:** [`add-core-service`](../openspec/changes/archive/2026-12-03-add-core-service/): the store, answer state machine, socket API, events, CLI and LaunchAgent install.
- **M2 Browser UI:** [`add-browser-ui`](../openspec/changes/archive/2026-12-04-add-browser-ui/): pairing, the strict CSP, the page types, reports and comments, Waiting on You and live updates.
- **M3 Claude Code plugin:** [`add-claude-code-plugin`](../openspec/changes/archive/2026-12-04-add-claude-code-plugin/): session tracking, the four hooks, the background `wait` and the skill.
- **Page deletion:** [`add-page-delete`](../openspec/changes/archive/2026-12-04-add-page-delete/): agents and the owner delete pages; a reused id keeps counting versions.
- **M4 Unattended reopen, Stop and notifications:** [`add-unattended-reopen`](../openspec/changes/archive/2026-12-04-add-unattended-reopen/): one setting turned on once, the reopen runner and its guards, Stop, macOS notifications.
- **M0 Wake spike:** [`add-wake-spike`](../openspec/changes/archive/2026-12-04-add-wake-spike/): picked the background `wait` ([decision 0001](decisions/0001-wake-idle-session.md)).
- **Card layout:** [`add-card-layout`](../openspec/changes/archive/2026-12-05-add-card-layout/): a Cards layout for the page list, with live previews.
- **UX polish:** [`add-ux-polish`](../openspec/changes/archive/2026-12-05-add-ux-polish/): search, sort and filters, the finder, pins, Clear Closed, the agent indicator and toasts.
- **Visual identity:** [`add-visual-identity`](../openspec/changes/archive/2026-12-05-add-visual-identity/): `DESIGN.md`, the Blueprint theme, the table list, page cards and the app icon.
- **Notifier registration:** [`fix-notifier-icon-registration`](../openspec/changes/archive/2026-12-05-fix-notifier-icon-registration/): install registers the helper with LaunchServices again.
- **Background waits in unattended runs:** [`fix-print-mode-wait`](../openspec/changes/archive/2026-12-05-fix-print-mode-wait/): hooks stop asking unattended sessions to keep a `wait` running.
- **M5 Switch over, code:** [`switch-over`](../openspec/changes/archive/2026-12-05-switch-over/): `publish` prints the page link, the owner's page patterns in the skill, the user-wide plugin.
- **Open-ended pages 1: block pages:** [`add-block-pages`](../openspec/changes/archive/2026-12-06-add-block-pages/): a `blocks` page type with typed inputs and show-if conditions (schema 6).
- **M6 Release builds:** [`add-release-builds`](../openspec/changes/archive/2026-12-06-add-release-builds/): versions from git, the signed release workflow, the plugin inside the binary, `service check`.
- **Report charts:** [`add-report-charts`](../openspec/changes/archive/2026-12-06-add-report-charts/): line, bar and scatter chart blocks in Markdown reports.
- **Keep submitted answers:** [`keep-submitted-answers`](../openspec/changes/archive/2026-12-06-keep-submitted-answers/): the form shows your saved answer, across reloads.
- **Match sent answers by client id:** [`match-answers-by-client-id`](../openspec/changes/archive/2026-12-06-match-answers-by-client-id/): the browser matches its sends to saved answers by client id.
- **Clear staged work only for the matching reply:** [`clear-staged-on-matching-reply`](../openspec/changes/archive/2026-12-07-clear-staged-on-matching-reply/): a reply clears only its own send.
- **Notifier app id:** [`fix-notifier-app-id`](../openspec/changes/archive/2026-12-07-fix-notifier-app-id/): the helper's new id, `local.agent-office.notify`, brought its icon back.
- **Notifier icon version:** [`fix-notifier-icon-version`](../openspec/changes/archive/2026-12-07-fix-notifier-icon-version/): a growing build number for the helper; superseded by the new app id.
- **Docs restructure and architecture docs:** [`restructure-docs`](../openspec/changes/archive/2026-12-09-restructure-docs/): architecture docs, a slim README with guide, operations and development docs, `AGENTS.md`, this roadmap shape, the decisions index and a link check.
- **Concept-first architecture docs:** [`add-conceptual-architecture`](../openspec/changes/archive/2026-12-10-add-conceptual-architecture/): a neutral concepts page, per-component contracts and Claude Code and macOS binding pages with honest boundary status, neutral openings on the as-built pages, and no TL;DR headings.
- **Agent-host seam in code:** [`add-agent-host-seam`](../openspec/changes/archive/2026-12-10-add-agent-host-seam/): one `AgentHost` trait and a `host/claude_code/` module, neutral signals on `POST /signals`, the `records_dir` column (schema 7), and a missing session-records folder now holds a reopen run back.
- **Replies on messages:** [`add-message-replies`](../openspec/changes/archive/2026-12-10-add-message-replies/): agents reply to a person's message or report comment with `agent-office reply`, the reply shows under it as a thread (schema 8), the owner replies back through a Replying To chip, and a pill notes replies that land out of view without moving the screen ([owner requests](#owner-requests-12102026), 1).
