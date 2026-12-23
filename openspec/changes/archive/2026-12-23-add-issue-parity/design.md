## Context

- **The repo:** a public GitHub repository with one workflow (`release.yml`) and no PR CI. It has GitHub's default labels, including `bug`, `enhancement`, `accessibility` and `documentation`. It has never had an issue.
- **Planning:** every piece of work is an OpenSpec change. The roadmap's In Progress and Planned table lists work, with "Not yet proposed" for items that have no change yet. The Owner Requests section holds the owner's words for larger asks.
- **The `personal-dev-workflow` skill (outside the repo):**
  - It treats the OpenSpec change as the work item.
  - An issue is optional; the change's proposal and PR link one when it exists.
  - Opening, closing or commenting on issues is an outward write, which needs the owner's yes.

## Goals / Non-Goals

**Goals:**
- A bug or request can start as a GitHub issue whose fields map onto an OpenSpec proposal.
- An issue and the change that picks it up link to each other, and the merge closes the issue.
- Someone who files an issue can see where it stands from the issue itself.
- The roadmap stays the full list of work and its status.
- The forms and the docs that describe them can't drift apart silently.

**Non-Goals:**
- Automation: no bot or workflow that opens changes from issues, syncs labels or comments on issues.
- Moving planned work out of the roadmap into issues.
- GitHub Projects, milestones, or labels beyond the two in D1.
- Reporting from inside Agent Office (D9).

## Decisions

The owner approved these on 12/23/2026 on the plan page, in two rounds: round 1 confirmed D2 to D8 as recommended, and round 2 settled D1 and D9.

- **D1: issues are the public front door and show their own status; the roadmap stays the full list of work.** (Changed by the owner at plan approval, 12/23/2026; the first draft kept issues to intake only.)
  - An issue records a bug or request in the words of whoever found it. It is also where people outside the project report things.
  - When work starts, an OpenSpec change is proposed with the issue linked in its Why. The issue stays open until the PR that archives the change merges and closes it (`Closes #n` in the PR body).
  - An issue shows where it stands, so its reporter needn't read the roadmap:

    | Issue | Means | Set When |
    |---|---|---|
    | Open, neither label | Received | It is filed |
    | `planned` | It has a roadmap row or a proposed change | The row or change is added |
    | `in progress` (replaces `planned`) | Its plan is approved and it is being built | The plan is approved |
    | Closed | Done, or won't be done | The PR merges, or the owner closes it |

  - Labels are moved by hand, with the owner's yes like any other issue write. Why labels: they can be read and filtered from the issue list. Their risk is going stale, so they change only at the steps in the table.
  - The roadmap lists all work, including work with no issue. If the two disagree, the roadmap is right.
  - Two details are the planner's, not in the owner's answers: closing an issue that won't be done, and the roadmap winning a disagreement. The merge approval page names them.
- **D2: two issue forms, Bug and Request, and no blank issues.**
  - Bug asks for (field ids in brackets): What Happened (`what-happened`), How to See It (`how-to-see-it`), What You Expected (`expected`), Version (`version`, from `agent-office --version`), Area (`area`) and Evidence (`evidence`: screenshots, log lines).
  - Request asks for: The Problem (`problem`), What You Want (`want`), What Done Looks Like (`done`) and Area (`area`).
  - The forms are worded for people who don't know the project: each opens with a line of plain text, and each field's description says what to write without assuming OpenSpec.
  - The two file names and the field ids are a contract. GitHub fills a form's text fields from a link's query (`issues/new?template=bug.yml&version=…`), which is how the app will open a report (D9). The test pins them, and a comment at the top of each form says so.
  - The forms are named Bug Report and Request. (The approved plan said Bug; GitHub's docs ask for a name longer than 3 characters, so it was lengthened in the branch review, 12/23/2026.) `version` is an `input`, `area` a single-choice `dropdown`, and the rest are `textarea`s.
  - The required fields are the ones a proposal can't be written without: `what-happened`, `how-to-see-it` and `area` for Bug; `problem` and `area` for Request.
  - `config.yml` sets `blank_issues_enabled: false` and adds one contact link to private vulnerability reporting, the address `SECURITY.md` gives: `https://github.com/jedibatman/agent-office/security/advisories/new`. Its `name` is "Report a security problem" and its `about` is "Report it privately, not in a public issue." (Removed after the merge; see After the Merge.)
  - GitHub still shows people with write access a "Blank issue" choice marked "Maintainers only", whatever `config.yml` says. The setting hides it from everyone else.
  - Why forms rather than Markdown templates: forms make the fields required and keep answers in labelled sections that are easy to copy into a proposal.
- **D3: areas are broad, and docs map them to capabilities.** The dropdown offers:
  - Browser UI
  - Service and CLI
  - Claude Code plugin
  - Mac app and menu bar
  - Notifications
  - Releases and updates
  - Docs
  - Not sure

  A table in `docs/development.md` maps each area to its spec capabilities. Each capability has one area:

  | Area | Capabilities |
  |---|---|
  | Browser UI | `browser-ui`, `browser-api`, `browser-access`, `live-updates`, `visual-identity` |
  | Service and CLI | `service-lifecycle`, `cli`, `agent-socket-api`, `page-store`, `answers`, `unattended-reopen` |
  | Claude Code plugin | `claude-code-plugin`, `session-tracking`, `session-wake` |
  | Mac app and menu bar | `mac-app`, `status-menu` |
  | Notifications | `notifications` |
  | Releases and updates | `release-delivery`, `self-update` |
  | Docs | None |
  | Not sure | None |

  Why not list the 19 capabilities: a person filing a bug doesn't know them, and the list would change with every new capability.
- **D4: links run both ways, by convention, with no automation.**
  - **Proposal to issue:** `openspec/config.yaml` gains `rules.proposal`: "If a GitHub issue started this change, link it in the first paragraph of Why." So `openspec instructions proposal` tells every agent to do it.
  - **PR to issue:** the PR template's `Closes` line.
  - **Roadmap to issue:** a "Not yet proposed" row may link its issue in the OpenSpec Change column, for example "Not yet proposed ([issue](…))". Once proposed, the row links the change, and the change links the issue.
  - **Issue to change:** the issue gets no comment. Its label shows the stage (D1), and the PR's `Closes` line shows on its timeline.
- **D5: a PR template that matches the workflow's descriptions.** Its headings are:
  - What Changed
  - OpenSpec Change
  - How It Was Tested
  - Not in This Change
  - After Merge

  These settle on one set of the headings recent PRs have used, with a `Closes` line under OpenSpec Change, and HTML comments saying what goes in each. Agents still draft PR text on a `draft` page; the template is the default for anyone opening a PR by hand.
- **D6: a unit test keeps them in step.** `web/src/repo/issueForms.test.ts` runs in `pnpm --dir web test`, which every change runs, and uses the `yaml` package already in `web/`. It checks that:
  - `.github/ISSUE_TEMPLATE/` holds exactly `bug.yml`, `request.yml` and `config.yml`;
  - each form parses and has `name`, `description` and `body`; its `labels` are exactly `[bug]` for `bug.yml` and `[enhancement]` for `request.yml`; its field ids are exactly D2's, and the ones marked required are exactly D2's required ones;
  - the area dropdown's options in both forms match the area table in `docs/development.md`, row for row, and the capabilities in that table are exactly the folders in `openspec/specs/`, each once, so a new capability can't go unmapped;
  - `config.yml` turns off blank issues and its contact link is the address in `SECURITY.md` (amended; see After the Merge);
  - the PR template has the D5 headings.

  Why a web unit test: it is the one test runner that already parses YAML and runs on every change, and tests there already read files outside `web/` (`design/tokens.test.ts` reads `DESIGN.md` with `yaml`; `blocks/constants.test.ts`, `code/seam.test.ts`). A shell script would need a YAML parser the repo doesn't have.
- **D7: no backfill.** Existing roadmap rows don't get issues. The first real issue is the next bug or request someone files. Why: backfilled issues would only copy the roadmap. Parity matters from intake onward.

- **D8: the merge cuts a release, and that's accepted.** `release.yml` builds a prerelease for any change outside `docs/`, `openspec/` and Markdown, so the new YAML forms and the test file trigger one, and the installed service in auto mode updates itself to a build with no product change. Excluding `.github/ISSUE_TEMPLATE/**` would still leave the test file, and excluding test files from releases is a wider choice than this change should make. One no-op update is harmless.
- **D9: reporting from Agent Office is its own change.** The owner's words (12/23/2026): "I envision having functionality baked into agent-office that helps to facilitate the feedback process from others that might use it that is akin to 'report an issue' or 'request a feature', and that needs to land somewhere." It lands in these issues. This change adds a roadmap row for it, "Report an issue from Agent Office", and keeps the forms ready for it (D2). Why separate: it needs UI, mock-ups and its own design. The starting idea is a control that opens the right form with the version filled in, so the person submits it on GitHub under their own account and the app sends nothing itself.

## Risks / Trade-offs

- **People may skip the forms.** Contributors can still file by API or by `gh issue create`, and maintainers can open a blank issue. That's acceptable for a one-owner repo.
- **Agents can't use the forms from the command line.** `gh issue create --template` sees only Markdown templates (see Assumptions). The Issues entry in `docs/development.md` tells an agent to write the form's field labels as `###` headings in the body, which is how GitHub renders a filed form, and to pass the form's label with `--label`. Filing still needs the owner's yes.
- **The test reaches across the repo.** A test under `web/` reading `.github/` and `docs/` follows the precedent D6 cites; its header comment says why it lives there.

## Migration Plan

The labels `planned` and `in progress` are created on GitHub right after the merge, on the merge approval page's yes, which names them. New files, docs and one planning rule. Revert the merge commit and delete the two labels to undo it. Merging it cuts a prerelease (D8).

## Open Questions

- The `personal-dev-workflow` skill already covers D4's links, but not D1's labels. Until the owner edits it, `docs/development.md` is what tells agents to move them.

## Assumptions

- GitHub reads issue forms from the default branch only. They take effect when the change merges to `main`.
- `gh issue create --template` doesn't work with YAML forms. The first plan assumed it did. `gh` 2.108.0 reads templates from GitHub's `issueTemplates` API, which returned an empty list for three public repositories that use only forms (checked 12/23/2026).
- GitHub's docs say people with write access keep a "Maintainers only" blank issue option (read 12/23/2026).
- GitHub's docs say "The `name` field must be more than 3 characters". Some public repositories do use `Bug`, but nothing here relies on that.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| Plan 1 (12/18/2026, `fcf5e7f`) | Fresh plan reviewer, shared with `fix-narrow-nav` | 1: group 1 ended with `issue_form_areas_match_the_docs_table` failing until group 2 | The area table moved into task 1.5; minors: D8 (the merge cuts a release, accepted), the test also checks every spec capability is in the area table, cross-repo test precedent cited |
| Plan 2 (12/18/2026, `3436b00`) | Same reviewer, confirmation pass | None | No further material findings. |

**Drift check (12/23/2026, against `823cfde`).** Main moved by six merged pull requests since the plan. Nothing overlaps: still 19 capabilities, the same `release.yml` path filter, no issues or templates. Two facts about GitHub were wrong and are corrected above: `gh` can't use forms, and maintainers keep a blank issue option. The area map, field ids and security address are now written out in full.

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| Plan 3 (12/23/2026, `317e013`) | Fresh plan reviewer, on the drift corrections | None | No further material findings. Five minors taken: the test checks the exact fields and which are required, form control types and the contact link's wording, the New Issue page check moved out of the tracked tasks, D5's source of headings, the rollback note |
| Plan 4 (12/23/2026, `5f49d74`) | Same reviewer, on the owner's answers | 2: "the one place status lives" would survive in three docs against the new D1; the roadmap row was approved in the owner's words, which the plan didn't hold | Confirmed at `49a0dc6`: no further material findings. Tasks 2.1 and 2.3 reword all three docs, checked with `git grep`; D9 quotes the owner and 2.3 gives the row's cells. Minors taken: D6 names the files and labels, the planner's own additions are marked, the rollback covers the labels |
| Branch 1 (12/23/2026, `9093947`, T1) | Fresh branch reviewer | None | No further material findings. Minors taken: the form renamed Bug Report, `AGENTS.md` says labels need the owner's yes, the roadmap summary names the new row. Both task groups were written in the main session and reviewed together here, not by one subagent per group; the reviewer found that acceptable for this size |

## Acceptance (12/23/2026)

- All four tests failed before the forms, template and table existed.
- `pnpm --dir web typecheck`: pass. `pnpm --dir web test`: 463 passed (after `pnpm --dir web build`, which `build.test.ts` needs).
- `sh scripts/docs/test.sh`: all passed. `sh scripts/docs/check-links.sh`: no broken link.
- `openspec validate add-issue-parity --strict`: valid. `openspec instructions proposal` shows the new rule. `git grep -n 'one place status lives' -- AGENTS.md docs` prints nothing.
- Seven deliberate breaks each failed the expected test: an area missing from one form, a required field made optional, a renamed id, a capability unmapped, a capability mapped twice, blank issues on, and a renamed PR heading.

## After the Merge (12/23/2026)

- **Merged** in [pull request 23](https://github.com/jedibatman/agent-office/pull/23) (`1a95c0cb`). The labels `planned` and `in progress` were created and read back.
- **Release:** the merge's release run failed before any step ran, because GitHub had no macOS runner free. Nothing was published, so the release comes with the next merge.
- **The New Issue page,** seen signed in as the owner, without filing an issue: it offers Bug Report, Request, a "Maintainers only" blank issue, GitHub's own "Report a security vulnerability" and our "Report a security problem". Both forms show their fields, required marks and label. A link fills in text fields (`version`, `problem`). `area=Not sure` in a link didn't select that area.
- **Two flaws, fixed in a follow-up** (owner, 12/23/2026), which amends D2 and D6:
  - Request opened with Area set to Browser UI, while Bug Report opened with None, though the two fields differ only in their help text. The cause wasn't found. Both forms now set `default` to Not sure, and the test checks it.
  - Security reporting was listed twice, because GitHub lists it itself while private vulnerability reporting is on. `config.yml` no longer has a contact link, and the test checks that.
  - GitHub reads these files from `main`, so both are checked once the follow-up merges, and the result goes in a comment on its pull request.
