# Tasks: Switch-Over Trial

No code in this change. Each machine step runs only after the owner's yes and is read back; see `design.md` for the constants and the steps. Failures are fixed forward; nothing is undone. Work on branch `docs/switch-over-trial` from `main` after `switch-over` (PR 1) merges. Groups run in order.

## 1. Cut-Over

Review tier: no code; one reviewer checks the before and after text of D1 steps 5–7.

- [x] 1.1 Confirm on `origin/main` that `switch-over` is archived (`git ls-tree origin/main openspec/changes/archive/` lists `*-switch-over`) and that `add-visual-identity` has merged (`switch-over` D1.5); if not, stop: this group waits
- [x] 1.2 Write the exact before and after text for D1 steps 5–7 from the files as they are now; one fresh reviewer checks it against `switch-over` D1 and D2 and this design's Global Constraints; fix material findings
- [x] 1.3 Publish `switch-over-cutover` (D1's steps with their commands, which steps are required, and the reviewed text), on It or in chat per Global Constraints; record the owner's answer. If a required step isn't approved, stop and ask again
- [x] 1.4 Run the approved D1 steps 0–8 in order, each read back on `switch-over-checks`
- [x] 1.5 D1 step 9: record the start date, end date, every read-back and the first It snapshot under "Trial Log"; commit "Record the switch-over cut-over" (on 12/5/2026, in a commit never pushed; carried over 12/17/2026, D6)

## 2. Trial Week

Review tier: none until the PR (records only); fixes are their own changes.

- [x] 2.1 Keep the Trial Log (D2): each incident as it is reported, with its fix change if any; commit as entries land — **Closed without entries (D6):** no incidents were reported; the week is summarised under Trial Week
- [x] 2.2 The daily It snapshot (D2); record it each day — **Not run (D6.2):** only the cut-over snapshot exists
- [x] 2.3 After any fix merges that changes the service or `plugin/`, with the owner's yes in chat, and only when the reinstall gate holds (D2), checked again just before the service stops: D1 step 0, build, a service backup (Global Constraints), `service install` with D1 step 2's read-backs, refresh the plugin (`switch-over` D4), D1 step 4; log the read-backs — **Not logged (D6):** fixes landed during the week and the service was reinstalled, but no read-backs were recorded in this change
- [x] 2.4 The `sessions/` folder check (D3), run by the owner; record it — **Not run (D6.2):** carried into Known Gaps
- [x] 2.5 The clock-across-a-sleep check, both cases (D3), putting the unattended-reopen setting back afterwards; record it — **Not run (D6.2):** carried into Known Gaps
- [x] 2.6 Case 8 (D3), if `switch-over` D1.8 holds, putting the unattended-reopen setting back afterwards; record it, or record that the owner dropped it — **Not run (D6.2):** carried into Known Gaps
- [x] 2.7 A visual parity note per pattern; gaps become their own changes. Its source, the UX reference in `docs/reference/`, was withdrawn on 12/11/2026 ([`open-source-repo`](../archive/2026-12-11-open-source-repo/) D4); this task needs a new source or the owner's call to drop it — **Dropped by the owner (D6.2)**
- [x] 2.8 At the end: mark each criterion (D2) met or not in the Trial Log; each unmet one gets its fix change

## 3. Decision

- [x] 3.1 Take the week's last It snapshot, then publish the `options` page `switch-over-retire` (D4) with the Trial Log summary and the criteria; record the owner's answer and date in `design.md` — decided in chat on 12/17/2026 from the evidence in the Trial Log; agents no longer run `it list` (D6)
- [x] 3.2 Carry out the chosen outcome's steps (D4) on a `decisions` page, each read back; for Retire It, every open It page is finished or dropped before the owner removes It; for Extend a Week, set the new start and end dates and repeat what D4 says (2.1–2.3 and 2.8, plus any M4 check or parity note still open)
- [x] 3.3 Commit "Record the switch-over decision"

## 4. Close

Review tier: T1 (records, status lines and the archive).

- [x] 4.1 `docs/roadmap.md` (M5 row and section only): Done, linking both archived changes and the decision; `README.md` status line names M5. Commit "Mark M5 done" — done as a Done row for this change next to the existing one for `switch-over`, with the decision named in it; status now lives only in the roadmap (AGENTS.md), so the README is unchanged
- [x] 4.2 Archive: `openspec archive switch-over-trial --yes --skip-specs`, then `openspec validate --all --strict`; confirmation pass over the archive commit
- [ ] 4.3 PR 2 per the workflow (draft page `switch-over-trial-pr`, where Global Constraints says; then push, open, merge, read back)
- [x] 4.4 Delete every page this change made that still exists (`switch-over-*`; in It only if It is still installed); set the Work Status row to Closed

## Acceptance

- [x] Cut-over read-backs, Trial Log, criteria and decision recorded in `design.md`
- [x] `openspec validate --all --strict` passes after 4.2
- [ ] PR 2 merged and read back
