# Decisions

## TL;DR

- Recorded decisions live in two places: decision records in this folder, and the numbered decisions (D1, D2 …) in each OpenSpec change's `design.md`.
- This page indexes both. Archived changes are frozen, so their decisions read as they were made; what the code does today is in [`docs/architecture/`](../architecture/).
- Decisions made only in code, with no record, are described as built under Design Choices in the [architecture overview](../architecture/README.md#design-choices-as-built), not here.

## Decision Records

| Record | Decision |
|---|---|
| [0001](0001-wake-idle-session.md) | Waking an idle open session: a background `agent-office wait` (owner's pick, 12/3/2026) |

## Decisions in Archived Changes

Each change's numbered decisions, oldest change first, as found by `grep -nE '^(### D[0-9]+|- \*\*D[0-9]+)' openspec/changes/archive/*/design.md`. Two archived changes have none: `add-wake-spike` has a `design.md` with no numbered decisions (its outcome is record 0001), and `fix-notifier-icon-registration` has no `design.md`.

### `add-core-service`

[design.md](../../openspec/changes/archive/2026-12-03-add-core-service/design.md), archived 12/3/2026.

| Number | Decision |
|---|---|
| D1 | Model, Errors and Schema (Task 1) |
| D2 | Pages, Shapes and State (Task 2) |
| D3 | Answers and Their State Machine (Task 3) |
| D4 | Event Model and Catch-Up (Task 4) |
| D5 | Service, Socket Authentication and Agent API (Task 5) |
| D6 | CLI (Task 6) |
| D7 | Launchd and Status (Task 7) |

### `add-browser-ui`

[design.md](../../openspec/changes/archive/2026-12-04-add-browser-ui/design.md), archived 12/4/2026.

| Number | Decision |
|---|---|
| D1 | Owner Decisions (Decisions Page, 12/3/2026) |
| D2 | Pairing Store (Task Group 1) |
| D3 | Browser Access Layer (Task Group 2) |
| D4 | Browser API Routes (Task Group 3) |
| D5 | Open Command (Task Group 4) |
| D6 | Web Scaffold and Live Data (Task Group 5) |
| D7 | Page Types and Safe Rendering (Task Group 6) |
| D8 | Staging, Submit and Version Safety (Task Group 7) |
| D9 | Messages, Answer Status and Waiting on You (Task Group 8) |
| D10 | Reports and Comments (Task Group 9) |
| D11 | Acceptance and Docs (Task Group 10) |

### `add-claude-code-plugin`

[design.md](../../openspec/changes/archive/2026-12-04-add-claude-code-plugin/design.md), archived 12/4/2026.

| Number | Decision |
|---|---|
| D1 | Session Tracking in the Store (Group 1) |
| D2 | Socket Routes and Connected Waits (Group 2) |
| D3 | Hook Command and Wait Session (Group 3) |
| D4 | Plugin, Skill and Install (Group 4) |
| D5 | Owner Decisions (12/3/2026) |

### `add-page-delete`

[design.md](../../openspec/changes/archive/2026-12-04-add-page-delete/design.md), archived 12/4/2026.

| Number | Decision |
|---|---|
| D1 | Owner Decisions (Decisions Page, 12/4/2026) |
| D2 | Store (Task Group 1) |
| D3 | Socket Route and CLI (Task Group 2) |
| D4 | Browser Route (Task Group 3) |
| D5 | Browser UI (Task Group 4) |
| D6 | Skill and Docs (Task Group 5) |
| D7 | Acceptance (Task Group 6) |

### `add-unattended-reopen`

[design.md](../../openspec/changes/archive/2026-12-04-add-unattended-reopen/design.md), archived 12/4/2026.

| Number | Decision |
|---|---|
| D1 | Store: Setting, Eligibility, Filter and Runs (Group 2) |
| D2 | Sessions and Hooks (Group 3) |
| D3 | Liveness and Dialog Helpers (Group 4) |
| D4 | Reopen Runner (Group 5) |
| D5 | Browser Routes and Events (Group 6) |
| D6 | Notifications (Groups 1 and 7) |
| D7 | Browser UI (Group 8) |
| D8 | Skill and Docs (Group 9) |

### `add-card-layout`

[design.md](../../openspec/changes/archive/2026-12-05-add-card-layout/design.md), archived 12/5/2026.

| Number | Decision |
|---|---|
| D1 | Owner Choices (12/5/2026) |
| D2 | Layout Switch |
| D3 | Grid and Tile |
| D4 | Held List in Two Layouts |
| D5 | The Grid Follows Changes, Animated (Owner Note 1) |
| D6 | Details on the Tile, Not a Popover |
| D7 | Previews: Every Page Live, Rendered Near the Screen (Owner Note 2) |
| D8 | Docs |

### `add-ux-polish`

[design.md](../../openspec/changes/archive/2026-12-05-add-ux-polish/design.md), archived 12/5/2026.

| Number | Decision |
|---|---|
| D1 | Owner Decisions (Decisions Page, 12/4/2026) |
| D2 | Store (Task Group 1) |
| D3 | Browser API (Task Group 2) |
| D4 | Web Data Layer (Task Group 3) |
| D5 | Page List (Task Group 4) |
| D6 | Finder (Task Group 5) |
| D7 | Toasts, Indicator, Header, Retry (Task Group 6) |
| D8 | Accessibility Pass (Task Group 7) |
| D9 | Acceptance (Task Group 8) |

### `add-visual-identity`

[design.md](../../openspec/changes/archive/2026-12-05-add-visual-identity/design.md), archived 12/5/2026.

| Number | Decision |
|---|---|
| D1 | Owner Choices (12/5/2026) |
| D2 | DESIGN.md |
| D3 | Blueprint Tokens |
| D4 | Type, Space, Shape, Motion |
| D5 | Icons |
| D6 | List Rows |
| D7 | Detail on Hover, Focus and Click: The Page Card |
| D8 | Live Preview |
| D9 | Finder Preview Pane |
| D10 | Page Store and Batched Reads |
| D11 | The Batch Route |
| D12 | Modal Confirm Steps |
| D13 | Loading States |
| D14 | App Icon |
| D15 | Theme Switch and Turn On (Plan Questions) |

### `fix-print-mode-wait`

[design.md](../../openspec/changes/archive/2026-12-05-fix-print-mode-wait/design.md), archived 12/5/2026.

| Number | Decision |
|---|---|
| D1 | The signal is `CLAUDE_CODE_SESSION_ATTENDED`, exactly `0` (12/5/2026) |
| D2 | `wait` refuses rather than only the skill advising (12/5/2026) |
| D3 | `--timeout` still waits (12/5/2026) |
| D4 | The hooks treat an unattended session like an open run (12/5/2026) |

### `switch-over`

[design.md](../../openspec/changes/archive/2026-12-05-switch-over/design.md), archived 12/5/2026.

| Number | Decision |
|---|---|
| D1 | Owner Decisions (12/5/2026, in chat; the decisions page was not reachable remotely) |
| D2 | Pattern Mapping (Group 2) |
| D3 | Page Link (Group 1) |
| D4 | User-Scope Plugin (Group 3; `switch-over-trial` D1 step 3) |
| D5 | The Cut-Over, Trial and Decision Are Their Own Change |

### `add-block-pages`

[design.md](../../openspec/changes/archive/2026-12-06-add-block-pages/design.md), archived 12/6/2026.

| Number | Decision |
|---|---|
| D1 | Owner Choices (12/6/2026) |
| D2 | The Page Type and Its Data |
| D3 | The Answer |
| D4 | Show-If |
| D5 | State and Page Rules |
| D6 | Drawing (Browser UI) |
| D7 | Staging and Carry-Over |
| D8 | Service |
| D9 | Skill |
| D10 | Docs |
| D11 | Fixed Types Stay |
| D12 | Where the Catalogue Goes Next |

### `add-release-builds`

[design.md](../../openspec/changes/archive/2026-12-06-add-release-builds/design.md), archived 12/6/2026.

| Number | Decision |
|---|---|
| D1 | Owner Choices (12/6/2026) |
| D2 | Versions |
| D3 | Release Workflow |
| D4 | Signing |
| D5 | Release Contents and Install |
| D6 | Plugin From the Binary |
| D7 | `service check` |

### `add-report-charts`

[design.md](../../openspec/changes/archive/2026-12-06-add-report-charts/design.md), archived 12/6/2026.

| Number | Decision |
|---|---|
| D1 | Owner Choices (12/6/2026) |
| D2 | Chart Blocks |
| D3 | Drawing |
| D4 | Chart State |
| D5 | The Table Shows Every Point (Q3) |
| D6 | Line-End Labels (Q2) |
| D7 | Comments Skip Charts |
| D8 | Series Colours |
| D9 | Skill |
| D10 | Docs |

### `keep-submitted-answers`

[design.md](../../openspec/changes/archive/2026-12-06-keep-submitted-answers/design.md), archived 12/6/2026.

| Number | Decision |
|---|---|
| D1 | Owner Choices (12/6/2026) |
| D2 | Telling That the Agent Replied, Without a Schema Change (Owner, 12/6/2026) |
| D3 | A New Version Starts From Your Last Answer (Owner, 12/6/2026; Open: Plan Questions 1 and 2) |
| D3b | Carry-Over Semantics in the Page Contract (Owner, 12/6/2026) |
| D3a | The Earlier-Version Route |
| D4 | Which Answer the Form Shows |
| D5 | The Lock |
| D6 | Change Answer, Unchanged Work and Storage |
| D7 | Submitted Tags |
| D8 | Answer Summaries |
| D9 | Docs |

### `match-answers-by-client-id`

[design.md](../../openspec/changes/archive/2026-12-06-match-answers-by-client-id/design.md), archived 12/6/2026.

| Number | Decision |
|---|---|
| D1 | The Page Read Lists Each Answer's Client Id (Owner, 12/6/2026) |
| D2 | One Used-Up Rule, by Client Id |
| D3 | The Stand-In Answer Carries Its Client Id |
| D4 | Docs |

### `clear-staged-on-matching-reply`

[design.md](../../openspec/changes/archive/2026-12-07-clear-staged-on-matching-reply/design.md), archived 12/7/2026.

| Number | Decision |
|---|---|
| D1 | Clear Only the Matching Send |
| D2 | The Reply's Reset Leaves Storage Alone |

### `fix-notifier-app-id`

[design.md](../../openspec/changes/archive/2026-12-07-fix-notifier-app-id/design.md), archived 12/7/2026.

| Number | Decision |
|---|---|
| D1 | A new id, `local.agent-office.notify` |
| D2 | Same bundle name and path |
| D3 | Keep the growing bundle version |

### `fix-notifier-icon-version`

[design.md](../../openspec/changes/archive/2026-12-07-fix-notifier-icon-version/design.md), archived 12/7/2026.

| Number | Decision |
|---|---|
| D1 | Build number from the commit count |
| D2 | Fail release builds that can't count |
| D3 | No other cache reset |
