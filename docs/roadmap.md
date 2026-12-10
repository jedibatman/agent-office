# Agent Office Roadmap

M0–M4, the UX milestone, their follow-ups, the docs restructure and the concept-first architecture docs are done and archived. Open now: the M5 trial week and M6's self-update. Planned: named migrations, Mermaid diagrams in reports, and the next steps of open-ended pages. This page is the one place status lives; each piece of work is an OpenSpec change in [`openspec/changes/`](../openspec/changes/), specs in force are in [`openspec/specs/`](../openspec/specs/), and how the system works is in [`architecture/`](architecture/).

## In Progress and Planned

| Work | OpenSpec Change | Status | Depends On |
|---|---|---|---|
| M5 Switch over: trial week | [`switch-over-trial`](../openspec/changes/switch-over-trial/) | In progress (records kept on the `docs/switch-over-trial` branch) | `switch-over` (done) |
| M6 Self-update | [`add-self-update`](../openspec/changes/add-self-update/) | Not started | `add-release-builds` (done); a free migration number ([storage.md](architecture/storage.md#schema-version-and-the-concurrent-branch-hazard)) |
| Named migrations | Not yet proposed | Planned | None (decided in `restructure-docs` D6) |
| Report diagrams (Mermaid) | Not yet proposed | Planned: starts with a spike under the real CSP | Report charts |
| Open-ended pages 2: mixed pages | Not yet proposed | Planned: columns, tabs, chart, stat and code blocks | Block pages; report charts |
| Open-ended pages 3: visual mock-ups | Not yet proposed | Planned: a diagram or sketch block drawn by our code, with the Mermaid spike | Block pages |
| Open-ended pages 4: interactive pages | Not yet proposed | Planned: content computed from input values; blocks fed from live state | Mixed pages |

## Direction

**Open-ended pages (owner, 12/6/2026).** Agents should get more open-ended ways to shape pages, not only fixed page types and chart shapes. On the design page `open-ended-pages` the owner picked Building Blocks: agents compose pages from a catalogue of blocks our UI draws, with no change to the CSP. Richer agent HTML and sandboxed agent code were passed over; sandboxed code stays out unless a real need appears that blocks can't meet. Block pages were the first step; `add-block-pages`'s design (D12) lists where the catalogue goes next, and the open-ended rows above follow it.

**Long-range ideas** (from the approved design of 12/3/2026; none planned yet):

1. Pages that agents write themselves, in a sandbox on their own origin (see the open-ended direction above, which prefers blocks).
2. Phone access over the local network.
3. Other agent apps, starting with Codex through its app-server. Nothing should block them.
4. An adapter for MCP Apps and elicitation.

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
