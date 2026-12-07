# Agent Office Roadmap

## TL;DR

Six milestones, M0–M5, plus a UX milestone between M4 and M5. M0 (wake spike), M1 (core service), M2 (browser UI), M3 (Claude Code plugin) and M4 (unattended reopen, as [`add-unattended-reopen`](../openspec/changes/archive/2026-12-04-add-unattended-reopen/), which supersedes the M4 slice notes below where they differ, notably the per-version confirmation) are done and archived, all as OpenSpec changes in [`openspec/changes/`](../openspec/changes/). The UX milestone is done and archived as [`add-ux-polish`](../openspec/changes/archive/2026-12-05-add-ux-polish/). Its follow-up, [`add-visual-identity`](../openspec/changes/archive/2026-12-05-add-visual-identity/) (a documented design system, a new theme, a table-like list, page cards with live previews, modal confirm steps and an app icon), is done and archived. Its own follow-up, [`add-card-layout`](../openspec/changes/archive/2026-12-05-add-card-layout/) (a Cards layout for the page list beside the table, with live previews), is done and archived. M5 becomes an OpenSpec change when it starts; its slice-level content is kept below until then. The vision is in the [approved design](specs/2026-12-03-agent-office-design.md). This roadmap and the changes replace the earlier build plan.

## Milestones

| Milestone | OpenSpec Change | Status | Depends On |
|---|---|---|---|
| M0 Wake spike | [`add-wake-spike`](../openspec/changes/archive/2026-12-04-add-wake-spike/) | Done: (b) background `wait` ([0001](decisions/0001-wake-idle-session.md)); archived with M3 | None |
| M1 Core service | [`add-core-service`](../openspec/changes/archive/2026-12-03-add-core-service/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/) | None |
| M2 Browser UI | [`add-browser-ui`](../openspec/changes/archive/2026-12-04-add-browser-ui/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/) | M1 |
| M3 Claude Code plugin | [`add-claude-code-plugin`](../openspec/changes/archive/2026-12-04-add-claude-code-plugin/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/) | M0, M1 |
| M4 Unattended reopen, Stop and notifications | [`add-unattended-reopen`](../openspec/changes/archive/2026-12-04-add-unattended-reopen/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/) | M0 (S0.6: whether resuming an app-owned session clashes with the app); M1; M2 (the unattended setting is in the UI); M3 (the run's own hooks) |
| UX polish (between M4 and M5) | [`add-ux-polish`](../openspec/changes/archive/2026-12-05-add-ux-polish/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/) | M4 (same API, event, model and web files; schema version 4); page deletion (row delete and Clear Closed build on it) |
| Visual identity (between M4 and M5) | [`add-visual-identity`](../openspec/changes/archive/2026-12-05-add-visual-identity/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/) | UX polish (the list, finder, confirm steps and toasts it restyles) |
| Card layout | [`add-card-layout`](../openspec/changes/archive/2026-12-05-add-card-layout/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/) | Visual identity (its previews and page store) |
| M5 Switch over | [`switch-over`](../openspec/changes/archive/2026-12-05-switch-over/), then [`switch-over-trial`](../openspec/changes/switch-over-trial/) | In progress: code and skill merged; trial next ([`switch-over-trial`](../openspec/changes/switch-over-trial/)) | M1–M4, UX polish; `fix-print-mode-wait` (same plugin spec and skill); `add-visual-identity` (same README and roadmap; the trial starts after it) |
| M6 Release delivery and self-update | [`add-release-builds`](../openspec/changes/archive/2026-12-06-add-release-builds/), then [`add-self-update`](../openspec/changes/add-self-update/) | In progress: `add-release-builds` archived, merging with its PR, then the cut-over; `add-self-update` after it | M5 cut-over (the installed service and user-scope plugin it changes); `add-self-update` needs `add-release-builds` merged and its first releases out |
| Page deletion | [`add-page-delete`](../openspec/changes/archive/2026-12-04-add-page-delete/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/) | M1, M2, M3 (same CLI, socket and schema files; the skill it edits) |
| Keep submitted answers | [`keep-submitted-answers`](../openspec/changes/archive/2026-12-06-keep-submitted-answers/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/); hands-on check passed on v0.1.0-pre.415 | M2 (the page view, staging and carry-over it changes); M3 (the skill it adds the item-id contract to); `add-release-builds` (the plugin installs at the binary's version) |
| Report charts | [`add-report-charts`](../openspec/changes/archive/2026-12-06-add-report-charts/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/); live check after reinstall | M2 (the report view and sanitiser), visual identity (`DESIGN.md` tokens) |
| Report diagrams (Mermaid) | None yet | Planned: follow-up change starting with a spike under the real CSP | Report charts (chart blocks in Markdown reports) |
| Open-ended pages 1: block pages | [`add-block-pages`](../openspec/changes/archive/2026-12-06-add-block-pages/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/); live check after reinstall (migrates the store to schema 6) | Keep submitted answers (block pages follow its submitted-answer rules); Report charts (merged first; its rows and text kept) |
| Open-ended pages 2: mixed pages | Not yet proposed | Planned: columns, tabs, chart, stat and code blocks | Block pages; Report charts (`add-report-charts`) for the chart block |
| Open-ended pages 3: visual mock-ups | Not yet proposed | Planned: a diagram or sketch block drawn by our code, with the Mermaid spike | Block pages |
| Open-ended pages 4: interactive pages | Not yet proposed | Planned: content computed from input values; blocks fed from live state | Mixed pages |
| Match sent answers by client id | [`match-answers-by-client-id`](../openspec/changes/archive/2026-12-06-match-answers-by-client-id/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/); hands-on check passed on v0.1.0-pre.498 | Keep submitted answers (closes the resend gap its review accepted) |
| Notifier icon version | [`fix-notifier-icon-version`](../openspec/changes/archive/2026-12-07-fix-notifier-icon-version/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/); the version bump didn't bring the icon back; superseded by the new app id | Release builds (M6) |
| Notifier app id | [`fix-notifier-app-id`](../openspec/changes/archive/2026-12-07-fix-notifier-app-id/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/); icon checked on pre.525 (12/7/2026) | Notifier icon version |
| Clear staged work only for the matching reply | [`clear-staged-on-matching-reply`](../openspec/changes/archive/2026-12-07-clear-staged-on-matching-reply/) | Done; archived, specs in [`openspec/specs/`](../openspec/specs/) | Match sent answers by client id (its review deferred this gap) |

Why each dependency: M2 builds on M1's shapes, catch-up rule and Waiting on You query. M3's task plan waits for M0's decision. M4's schema and claim filter are built in M1 (the filter is changed in M4, see below), its runner relies on M0's S0.6 finding about resuming app-owned sessions, its unattended setting is turned on in the M2 UI, and it guards against the run's own M3 hooks. M5 comes last.

**Owner direction (12/6/2026).** On approving the report charts plan, the owner asked that agents get more open-ended ways to customise pages, rather than only fixed shapes chosen for them. Report charts ship as approved; later changes should lean towards capabilities agents can shape themselves.

M1 already includes the schema, the state machine and the API that M2–M4 need, so later milestones add features without changing M1's core. The one exception is M4's change to the claim filter (owner decision 12/3/2026, below).

## M2: Browser UI

Done and archived. The task plan, design and acceptance map are in [`add-browser-ui`](../openspec/changes/archive/2026-12-04-add-browser-ui/). The slices below are the roadmap summary it was planned from.

- **S2.1 Pairing.**
  1. `agent-office open` asks the service for a one-use code: 32 random bytes in base64url, valid for 10 minutes. It then opens `http://127.0.0.1:<port>/#pair=<code>`.
  2. The UI posts the code with the header `X-Agent-Office: 1`.
  3. The service sets a cookie `ao_session`: HttpOnly, SameSite=Strict, `Path=/api`, with a random value stored only as a hash.
  4. Host and Origin are checked on every request.
- **S2.2 Strict CSP and app shell.** The CSP allows scripts, styles and images from the site only. No unsafe-inline or unsafe-eval. object-src and base-uri are none, and frame-ancestors is none. The shell is Vue 3 and Vite, built with pnpm and embedded in the binary (owner decision, 12/3/2026; this replaced Preact). Trusted Types allows only the `dompurify` and `vue` policies.
- **S2.3 Browser API on TCP.** List pages, get a page and its answers, submit, and SSE `/api/events`. All of it needs the cookie.
  - Submissions here are person-made, carry the on-screen version, and carry a client id that the UI makes (ULID).
  - The UI keeps unsent submissions in memory and retries them with the same client id.
- **S2.4 Real-time.**
  - The UI subscribes, then reads the snapshot (the M1 Task 4 catch-up rule).
  - When a new version arrives, staged choices carry over to any item whose id still exists and whose content is unchanged; a pick on a changed item is cleared (owner decision, 12/3/2026). New and changed items are highlighted.
  - Submit stays disabled until the version shown is current.
  - A short banner covers the rare race where a new version lands between your click and the save.
  - If an answer is refused as stale, the page reloads and keeps the staged choices.
- **S2.5 Page types.** Options, decisions, plan, draft, checks and work are components built on the M1 Task 2 shapes. Each answer shows its status: held, taken or set aside.
  - Agent strings always render as text, never as markup. Links and images allow only http, https and mailto (M1 already refuses `url` and `pageUrl` fields with any other scheme).
  - `summary` is light Markdown drawn by the UI and never as HTML; links inside it follow the same scheme rule.
  - Defaults from the it-pages shapes (`other`, `allowNote`, `choices`, `doneDays`, `staleHours`) are applied in the UI; M1 stores data as published.
- **S2.6 Reports and comments.**
  - Links in reports and in `summary` Markdown keep only the http, https and mailto schemes.
  - The service renders Markdown with pulldown-cmark.
  - The client sanitises all report HTML with DOMPurify, following the spec's tag, attribute and link rules, into an inert document. It inserts the nodes into a shadow root and applies a report-only stylesheet.
  - Comments are `Comment`-kind answers whose anchor is a text range, captured with the composed-ranges API.
- **S2.7 Typed messages and Waiting on You.** A message box on every page sends `Message`-kind answers. A Waiting on You view uses `waiting_on_you`.
- **Acceptance:**
  - A Playwright end-to-end test answers each type and proves live updates and carry-over across a version change.
  - It also proves that Submit stays disabled until the version shown is current, and that a stale refusal reloads the page with the staged choices kept.
  - It also proves that a report containing `<script>`, `onerror` or a `javascript:` link runs nothing.
  - The CSP header is asserted.
  - On an idle Mac, page loads take under 200 ms at the 95th percentile, measured in the Playwright test.

## M3: Claude Code Plugin (Slice Level; Task Plan After M0)

- **S3.1** A `plugin/` folder containing hooks and a skill. Hooks call the CLI.
- **S3.2 Hooks.**
  - **SessionStart:** registers the session (M3 adds the sessions route and CLI command for this; M1 has none).
  - **PostToolUse:** runs `take` and returns the answers as `additionalContext`, marked "separate answers; act on each id once".
  - **Stop:** if answers are held and `stop_hook_active` is false, blocks with them.
  - **UserPromptSubmit:** adds them.
  - Answers are acked only after the hook's output is written. That is `take`'s own order.
  - Turn tracking comes only from hooks. A turn with no hook for 30 minutes counts as over.
- **S3.3** Wake an idle open session with a background `wait`, as [decision 0001](decisions/0001-wake-idle-session.md) chose (owner, 12/3/2026):
  - The skill tells the agent to keep `agent-office wait` running in the background. When it exits, the agent runs `take`, acts on the answers, and starts the wait again before ending its turn.
  - M3 adds a record of which sessions have a `wait` connected. If a session has none when its turn ends, the Stop hook blocks once and tells the agent to start one.
  - With no wait running, answers wait for your next message or the next turn, and the hooks deliver them.
  - `/clear` gives a session a new id, and the Code tab doesn't mark it as a clear. The task plan says what happens to answers held under the old id.
- **S3.4** The skill covers the M1 Task 2 shapes and these rules:
  - act only on a matching version, and once per answer id;
  - ignore answers that aren't person-made when anything consequential is involved;
  - no secrets or local paths on pages;
  - patch only your own Work row.
- **Acceptance:** in a real Code-tab session, an answer arrives while the session is busy, while it's idle and on your next message, and each is acted on once.

## M4: Unattended Reopen, Stop and Notifications (Slice Level; Task Plan at Start)

The schema for this milestone already exists (M1 Task 1).

**Owner decision 12/3/2026:** the per-version confirmation is replaced by one setting the owner turns on once, and a page is eligible whenever its agent requests it; a run still takes only person-made answers made after the last Stop. M4 therefore changes the M1 claim filter (dropping its confirmation conditions) and reworks the page switch and dialog work in S4.1 below.

- **S4.1 Per-version confirmation.**
  - The agent requests it with `--request-unattended`.
  - You turn it on in the UI. The service then shows a native dialog through `osascript -e 'on run argv' … -- <title> <version>`, so the title is never part of the script text. The dialog uses `giving up after 60`.
  - Only an exact "Confirm" result sets `confirmed_version` and `confirmed_ms`.
  - A new version or a take-over clears it.
- **S4.2 Reopen runner.** A run starts only if every rule holds:
  - the page's `confirmed_version` equals its current version;
  - the answers are person-made, made after `confirmed_ms`, and made after `last_stop_ms`;
  - the session's process isn't alive, and its transcript hasn't changed in 20 s;
  - fewer than 2 runs are active;
  - the session has had at most 1 run start in the last 5 minutes.

  The run is `claude --resume <id> --print --permission-mode dontAsk --allowedTools 'Bash(agent-office:*)'` in the recorded folder.

  - **Input:** up to 8 answers go in one message on stdin, along with the note from the spec.
  - **One run per session at a time.** The runner renews its claims every 10 s for the life of the run, so the run's own hooks can't take the same answers again.
  - **Time limit:** each run has a 15-minute cap and is recorded in `runs`.
  - **Exit 0:** the answers are acked. If an ack then fails with `LeaseLost`, that is recorded as the run's outcome and not retried.
  - **Any other exit:** the answers are released, and the next run carries the note that the earlier turn was cut off. After 3 failed runs, the answers are set aside.
- **S4.3 Stop.** It kills the run, sets `last_stop_ms` on every page the session owns, and sets aside both the run's claimed answers and any held answers made before that moment. A Stop doesn't count toward the 3-failure cap.
- **S4.4 Notifications.** One is sent when a page enters Waiting on You, and clicking it opens that page. The mechanism is settled in a one-hour test at the start of M4: an ad-hoc-signed helper `.app` versus `osascript`.
- **Acceptance:** each of these is tested:
  - a confirmed page reopens a closed session;
  - an unconfirmed page never does;
  - an answer that isn't person-made, was made before confirmation, or was made before Stop never triggers a run;
  - a new version clears confirmation;
  - a title containing `" & do shell script "` can't affect the dialog;
  - Stop ends the run.
  - `reopen_run_does_not_redeliver_its_own_answers`.
  - `unattended_run_hooks_cannot_take_unconfirmed_page_answers`.

## Page Deletion

Not a numbered milestone: the owner asked on 12/4/2026 that every task clean up the pages it publishes, and agent-office could only close a page. The plan, decisions and acceptance are in [`add-page-delete`](../openspec/changes/archive/2026-12-04-add-page-delete/). In short: agents delete their own pages with `agent-office delete <id>` (refused while answers are undelivered; `--force` for work pages), the owner deletes any page from the browser after a confirm step that names undelivered answers, and a reused id keeps counting versions.

## Open-Ended Pages

Not a numbered milestone: the owner asked on 12/6/2026 for agents to get "more open ended capabilities to customize the experience" than fixed page types and chart shapes. On the design page `open-ended-pages` the owner picked Building Blocks (agents compose pages from a catalogue of blocks our UI draws, with no change to the CSP) over richer agent HTML and sandboxed agent code, and Richer Inputs as the first step. The first change, [`add-block-pages`](../openspec/changes/archive/2026-12-06-add-block-pages/), adds a `blocks` page type with typed inputs and show-if conditions; its design (D12) lists where the catalogue goes next. Sandboxed agent code stays out unless a real need appears that blocks can't meet.

## UX Polish (Between M4 and M5)

Asked for by the owner on 12/4/2026 so the M5 side-by-side week is a fair trial. Planned from the gap table in the [It UX reference](reference/it-ux.md). The plan, decisions and acceptance are in [`add-ux-polish`](../openspec/changes/archive/2026-12-05-add-ux-polish/). In short: search, sort and a Waiting, Open or Closed filter on a list with richer rows; a Command-K finder; pins; delete from list rows and Clear Closed Pages; an agent-working indicator and a made-by line; short in-app toasts when a page starts waiting; Try Again on read errors; an accessibility check. Nothing an agent does moves the screen.

## M5: Switch Over

Planned as two changes. [`switch-over`](../openspec/changes/archive/2026-12-05-switch-over/) (code and docs, archived with its PR): `publish` prints the page link; the owner's page patterns and approval rules, rewritten from the it-pages skill, folded into the plugin's `agent-office` skill; the plugin installed user-wide. [`switch-over-trial`](../openspec/changes/switch-over-trial/) (records only): a cut-over of the owner's machine, one step at a time with the owner's yes; a one-week trial where new pages go to agent-office and pages already open in It finish there; then the owner retires It, or extends the trial and fixes the gaps forward (no going back, owner 12/5/2026). The trial also closes the M4 leftovers: case 8 of the hands-on check and the two hardware checks (the `sessions/` folder with nothing open, clocks across a sleep).

## M6: Release Delivery and Self-Update

Asked for by the owner on 12/6/2026: install and update agent-office from GitHub releases instead of building from the checkout, and let the installed app notice updates and, when the owner switches it on, install them itself. Direction picked on the options page `release-updates-direction` (recorded in `add-release-builds` D1): an updater of our own on GitHub Releases, the private repo read through the owner's `gh` login, GitVersion semver with every merge to `main` a prerelease and a hand-pushed `vX.Y.Z` tag a stable release, a self-signed code-signing certificate, the plugin carried inside the binary, Notify by default with Install Automatically as a setting, this Mac on Prerelease, Apple Silicon only and no Homebrew for now.

Two changes, in order:

1. [`add-release-builds`](../openspec/changes/archive/2026-12-06-add-release-builds/): versions, the release workflow, signing, the plugin from the binary, `service check`, installing from a release, and the cut-over of the owner's machine to release builds.
2. [`add-self-update`](../openspec/changes/add-self-update/): the update setting and check, the guarded installer (checksum, pinned signature, migration on a database copy, record backup, swap, restart), quiet moments for automatic installs, `agent-office update`, the Settings section, the header notice and notifications.

Fail forward holds: nothing is rolled back, so every guard runs before the swap. The approved design's non-goal "self-update" is lifted by M6.
