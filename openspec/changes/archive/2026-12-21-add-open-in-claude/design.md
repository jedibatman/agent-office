# Design: Add Open in Claude

## Context

What was found on 12/21/2026, on `main` at `868c703`, desktop app 19.39161.7 and Claude Code 2.1.353:

- **The id.** The desktop app gives each Code-tab session an id of the form `local_<uuid>` and sets `CLAUDE_CODE_HOST_SESSION_ID` in the session's process. A hook inherits it (seen in a test hook). All 11 sessions running that day had one in their session records; the 6 compared with the app's own session list matched, after the app had been restarted.
- **The link.** The app's session tools give `claude://claude.ai/epitaxy/<id>` as each session's link. It isn't in the public documentation. Public reports ([90290](https://github.com/anthropics/claude-code/issues/90290), [112138](https://github.com/anthropics/claude-code/issues/112138)) ask for documented links; the second says this form opens the right session and drops any query or fragment.
- **The Browser pane.** [117544](https://github.com/anthropics/claude-code/issues/117544) reports that the link does nothing when clicked inside the app's own Browser pane, with no error.
- **A clear** gives the session a new Claude Code id and keeps the desktop id (decision [0002](../../../docs/decisions/0002-wake-by-session-push.md), test session B). **Close and resume** keeps both.
- **A child session** (`claude -p` run from a desktop session's Bash tool) inherits its parent's desktop id.
- **Link check (task 0.2, 12/21/2026).** `osascript` with `open location` on stdin exited 0 each time. A running session came to the front. An archived session opened for viewing and stayed archived. An id the app doesn't know showed an empty session pane and created nothing.

What the code does today:

- `record_signal` stores a session's folder, records folder and `PATH`; a missing `PATH` keeps the stored one ([sessions.rs](../../../crates/ao-core/src/sessions.rs)).
- The store gets the host's label rule at start (`Store::set_label_rule`) and puts `label` in `OwnerStatus`, which `GET /api/pages`, `GET /api/pages/{id}` and `POST /api/page-previews` return.
- `agent-office open` hands a URL to `osascript` on stdin after checking its characters, with a 30 s limit ([cli/open.rs](../../../crates/agent-office/src/cli/open.rs)).
- `PageRow.vue` serves both lists; `PageTile.vue` draws a card; `PageHeader.vue` draws the made-by line.

## Goals / Non-Goals

**Goals**
- One click from a page, a row or a card to the owning desktop session.
- The same behaviour in every browser that can use Agent Office.
- Claude Code's names, id format and link stay inside its binding.

**Non-Goals**
- Terminal, SSH or cloud sessions.
- Opening a place inside a session.
- Showing whether a session is listening, archived or still exists.
- A link you can copy.

## Global Constraints

- Signal field and column: `host_ref`, text, 1 to 128 of `A-Za-z0-9_-`.
- Claude Code's accepted form: `local_` then 1 to 64 of `A-Za-z0-9-`.
- Link: `claude://claude.ai/epitaxy/<id>`. Label: `Open in Claude`.
- Owner status field: `open_label`, text or null.
- Route: `POST /api/pages/{id}/open-session`, body `{}`, reply `{"opened": true}`.
- Error codes: `no_session_link` (409), `open_failed` (500).
- Migration: `0010_host_ref.sql`, schema 10. Recheck the number against `origin/main` before merging (AGENTS.md, Migration Numbers).
- No file under either crate's `src/` outside `src/host/` names Claude (`seam.rs`), and no `web/src` file outside tests does.

## Decisions

### D1: On a Page, the Control Sits on the Made-By Line (Owner, 12/21/2026)

"By agent-office · Idle · changed 5 min ago · Open in Claude". It is last on the line. The line wraps in a narrow window, so `fix-narrow-nav`'s header plan is unaffected, and the listening display can join the line later.

### D2: In the Lists, an Icon in Every Row (Owner, 12/21/2026)

A 2 rem column before Pin in the table, and a button before Pin in a card's footer. A session with no link leaves the place empty, so Pin and Delete never shift.

The card footer has no room for a third 2 rem cell at its narrowest: 19 rem less padding and border is 278 px, and the cells and gaps would need 288. So the spacer column goes, the agent cell takes the free space with its dot at the start, and the three buttons share one cell with 4 px gaps: `1.5rem 5.75rem minmax(1.75rem, 1fr) auto`, which needs 272 px. The agent cell's tooltip wrapper stays 1.75 rem wide at the start of its column (`justify-self: start; width: 1.75rem`), so blank footer space shows no tooltip.

### D3: The Service Opens the Session (Owner, 12/21/2026)

The browser posts to the service, and the service gives the link to macOS through the launcher `agent-office open` uses. Rejected: a plain link (reported to do nothing in the desktop app's Browser pane, and most browsers ask first), and a plain link with the service as a backup in the pane (two behaviours, told apart by an undocumented browser name).

### D4: No Control Without a Link (Owner, 12/21/2026)

A terminal session has no desktop id, so the control isn't drawn. Nothing explains its absence.

### D5: The Store Keeps a Neutral Host Reference (Planning, 12/21/2026)

`sessions.host_ref` holds an opaque reference the agent host gives a session, as `records_dir` and `path_env` hold neutral values today. A signal without one keeps the stored value, because an unattended reopen runs outside the desktop app and must not lose the link. A run is started without the service's own `CLAUDE_CODE_HOST_SESSION_ID`, which a service started by hand in a desktop session would pass on. The cost: a desktop session later resumed in a terminal keeps its link, which opens the desktop's copy of the same conversation.

A signal that changes the stored reference sends `SessionChanged` (one event if the turn changes too), so an open page shows the control without a reload. Sessions from before the upgrade get theirs at their next signal.

### D6: The Binding Makes the Link, the Browser Gets a Label (Planning, 12/21/2026)

`AgentHost::session_link(host_ref)` returns the URL and label, or `None` when the reference isn't in the host's form. The store takes an `OpenLabelRule` beside the label rule and reports `open_label` in the owner status. The browser draws the control when `open_label` isn't null and uses it as the text, so the web UI names no host. Neither the reference nor the URL is in any browser reply.

### D7: The Route Takes a Page, Never an Address (Planning, 12/21/2026)

`POST /api/pages/{id}/open-session` looks up the page's session, asks the binding for the link and launches it. It sits behind the same cookie, header and `Origin` checks as every other route that changes something. The socket doesn't check which session a signal comes from, so a dishonest process running as the owner could point any page's control at another of the owner's sessions. It still takes the owner's click and only shows a session, and such processes are already outside the threat model (`security.md`).

`no_session_link` and `open_failed` belong to this route alone, in the usual `{code, detail}` shape; they are not added to the core `Error`, whose codes are store errors. A small `OpenSessionError` in `browser_api.rs` (`Store(Error)`, `NoSessionLink`, `OpenFailed`) makes the reply and logs route, page id and code.

`opened` means macOS accepted the link. The service can't tell whether the app then found the session.

### D8: One Launcher (Planning, 12/21/2026)

`launch` and its helpers move from `cli/open.rs` to `crates/agent-office/src/launcher.rs`, with an error of its own that the CLI turns into its launch error and the route into `open_failed`. The character check, stdin hand-over, 30 s limit and debug-only test opener stay as they are. The route runs it on a blocking thread.

Today the launcher falls back to the real `osascript` when no test opener is set. With test hooks on it now refuses instead. The web tests run with hooks off, so `harness.ts` also gives every service a stand-in opener that records its stdin, and can be told to fail.

### D9: After a Clear, the Control Opens the Same Desktop Session (Planning, Shown to the Owner 12/21/2026)

The page still belongs to the old conversation, and its control opens the desktop session, which now shows the new one. That is where the owner would go to carry on, so nothing special is done. A page published by a child session (`claude -p` run from a desktop session) opens its parent, whose id it inherits.

### D10: Words and Behaviour (Planning, 12/21/2026)

- The header shows the icon and `open_label`. In a row or card it is an icon button named `<open_label>: <title>`, with `open_label` as its tooltip.
- While a request is on its way another press does nothing, and the button is never `disabled`, so focus stays.
- When a session without a link takes the page over, a focused button stays, with `aria-disabled` and doing nothing, until focus leaves it: no agent moves the owner's focus. The app coming forward blurs the window, not the button, and a card that moves gets focus back in the same tick, so neither counts (branch review, 12/21/2026).
- Failure says "Not opened (<code>)": beside the header control with `role="alert"`, or in the row's or card's existing problem line. Pin and open share that line: the latest one's message shows, and pressing either clears it. On a gone page's row or card the button carries `aria-disabled` and does nothing, as Pin does. Success says nothing; the app coming forward is the answer.
- The icon is the existing `open` (`SquareArrowOutUpRight`), which nothing uses yet.
- It is a button, not a link, because it acts through the service.
- It works only on the person's press; no event opens a session.

## Interfaces

**Group 1 produces** (`ao-core`)
- `Store::record_signal(…, path: Option<&str>, host_ref: Option<&str>, now_ms: i64)`
- `pub type OpenLabelRule = Box<dyn Fn(&str) -> Option<String> + Send>` and `Store::set_open_label_rule(&mut self, OpenLabelRule)`
- `OwnerStatus.open_label: Option<String>`
- `Store::page_host_ref(&self, id: &PageId) -> Result<Option<String>, Error>` (`NotFound` for no page)

**Group 2 consumes** those and **produces** (`agent-office`)
- `host::SessionLink { url: String, label: &'static str }`
- `AgentHost::session_link(&self, host_ref: &str) -> Option<SessionLink>` and `AgentHost::open_label_rule(&self) -> OpenLabelRule`
- `claude_code::env::host_ref() -> Option<String>`, sent by the hook as `host_ref`
- `launcher::launch(url: &str) -> Result<(), LaunchError>`
- `AppState.host: Arc<dyn AgentHost>`, cloned before the runner takes it
- `POST /api/pages/{id}/open-session`

**Group 3 consumes** `open_label` and the route, and **produces** (`web/src`)
- `openSession(pageId: string): Promise<{ opened: true }>` in `api.ts`
- `useOpenSession(pageId: () => string, live: () => string | null | undefined, problem: Ref<string>)` in `agent/openSession.ts`: `{ label, withdrawn, opening, onFocus, onBlur, open }`, shared by the header, row and card. Rows and cards pass `useListedPage`'s `problem`; the header passes its own
- In `web/e2e/harness.ts`: the stand-in opener for every service, a way to read what it was given and to make it fail, and a `hostRef` argument on `hook()`

## Review Focus

- A reference that isn't in the host's form can't reach the launcher, whichever way it got into the database.
- No id, URL or folder in a browser reply or a log line.
- A signal without a reference leaves the stored one alone.
- The hook never fails a turn, whatever the variable holds.
- Column and footer alignment with and without the control; Pin and Delete where they were relative to the right edge.
- Focus restore, the gone guard, the moved-tile click guard and the page card's action cells all know the new button.

## Risks / Trade-offs

- **The link form is undocumented** and could change in an app update. The control would then open the app without the session, or do nothing. It lives in one function of the binding.
- **`opened` can be true while nothing visible happens**, such as an empty session pane for a deleted session (task 0.2). Nothing harmful happens.
- **During an upgrade,** a hook from the new binary can reach the old service, which refuses the unknown field; that one signal is lost and the hook still exits 0. A prompt or step hook delivers no answers either; they stay held and the next hook delivers them. A Stop hook still delivers, and only its signal is lost. The window is the restart.
- **Schema 10** means the start guard can't put the previous build back (its rule for schema changes).

## Ordering and Overlap

On 12/21/2026 there were no open PRs, `origin/main` was still `868c703`, and migration 10 was free. `fix-narrow-nav` (planned) changes `.head-row` and the nav, not the made-by line or the lists; both edit `DESIGN.md` and `app.css`, so the second to land merges `main` first. Its overflow test covers the page list at 320, 375 and 414 px, and this change makes the table's fixed columns, gaps and padding about 572 px instead of 528, so its narrow row layout must place the new button too. `feat/add-option-mockups` (planned, unbuilt) also expects to add a migration: whichever lands second renumbers. The reconnect change and the listening display aren't planned yet.

## Baseline

12/21/2026, `868c703` in a separate worktree: `cargo test` 871 passed (3 ignored), `pnpm --dir web test` 411, `pnpm --dir web e2e` 325, and fmt, clippy, typecheck, build, `design:lint` and the link check clean. No existing failures.

## Acceptance

12/21/2026, `902ab33`: `cargo test` 893 passed (3 ignored), `pnpm --dir web test` 416, `pnpm --dir web e2e` 340. `cargo fmt --check`, clippy with `-D warnings`, typecheck, both builds, the link check and `openspec validate --strict` clean; `design:lint` 0 errors and 16 warnings, as on `main`. `origin/main` was still `868c703`, its last migration `0009_updates.sql`, so 10 is free.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 (12/21/2026) | Fresh plan reviewer | 5: schema 10 and the event rule contradicted existing specs; tests could open the real app; the icon key already exists; existing tests that must change weren't named | All fixed, with the 7 minor findings: deltas for `service-lifecycle` and `live-updates`, a stand-in opener everywhere, the `open` icon reused, the tests named |
| 2 (12/21/2026) | Second fresh reviewer | 1: other test hooks would inherit the developer's desktop id and fail the suite | Fixed, with 3 minor: `AppState.host` named, focus wording, the opener choice testable without the environment |
| 3 (12/21/2026) | Same reviewer, over the fixes | None: "No further material findings" | 1 minor applied: test services drop the desktop id too |
| Plan approval (12/21/2026) | Owner, plan page version 1 | None | Approved as written; the link check could run straight away |
| Group 1 (12/21/2026) | Fresh task reviewer, `87bd81f` | None | 2 minor applied: a page whose session row is gone is tested, a stale test comment |
| Group 2 (12/21/2026) | Fresh task reviewer, `c8fd301` | None | 3 minor applied in `38d5431`: an open whose browser has gone is logged, the test-hooks refusal is tested through the CLI, the upgrade risk says answers wait for the next hook |
| Group 3 (12/21/2026) | Fresh task reviewer, `b0dc4e3` | None | 2 minor applied in `e4b80c3`: a held row keeps the last owner it was drawn with (`HeldList.vue`, added to the plan so focus stays on a deleted row), the gone card's button is tested |
| Group 4 (12/21/2026) | Fresh docs reviewer, `924328f` | 1: DESIGN.md still said the page card opens from every cell but Pin and Delete | Fixed, with 3 minor: when older sessions get the control, which sessions send the id, a source link |
| Branch, T3 (12/21/2026) | Six independent reviewers and a verifier, `e5da5d6` | 1, raised by 2 of 6 and confirmed: a session without a link taking a page over removed the focused control, and focus with it | Fixed with a test in each place. 5 minor applied: a reopened run drops the service's own desktop id (4 of 6), the plan names the files that changed, the held-row rule is a requirement, the upgrade risk is right about Stop, the guide covers a session resumed in a terminal |
| Confirmation 1 (12/21/2026) | Fresh reviewer, `e5da5d6..3ee9bef` | 1: in Cards, after a mouse click, the takeover also moves the card, and the move counted as focus leaving | Fixed with a two-card test. 3 minor applied: the deleted-row rule holds only while the list is held, the held row's agent dot is tested, two docs name the removed variable |
| Confirmation 2 (12/21/2026) | Same reviewer, `3ee9bef..902ab33` | None: "No further material findings" | None |
