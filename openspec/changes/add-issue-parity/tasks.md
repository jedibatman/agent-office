## 1. Forms, Template and Their Test (Review Tier T1)

- [x] 1.1 Write `web/src/repo/issueForms.test.ts` (D6) with `issue_forms_parse_and_require_their_fields`, `issue_form_areas_match_the_docs_table`, `issue_config_turns_off_blank_issues` and `pr_template_has_the_workflow_sections`. All four fail before 1.2 to 1.5.
- [x] 1.2 Add `.github/ISSUE_TEMPLATE/bug.yml` and `.github/ISSUE_TEMPLATE/request.yml` (D2, D3). Test: `issue_forms_parse_and_require_their_fields` passes.
- [x] 1.3 Add `.github/ISSUE_TEMPLATE/config.yml` (D2). Test: `issue_config_turns_off_blank_issues` passes.
- [x] 1.4 Add `.github/pull_request_template.md` (D5). Test: `pr_template_has_the_workflow_sections` passes.
- [x] 1.5 In `docs/development.md` Conventions, add the area-to-capability table (D3). Test: `issue_form_areas_match_the_docs_table` passes, and so do the other three.

## 2. Conventions and Docs (Review Tier T1)

- [x] 2.1 In `docs/development.md` Conventions, add an Issues entry (D1 with its label table, D4, the forms' fixed names and ids from D2, and how an agent files one with `gh`, from the design's Risks) above the area table, and add the new files to Repo Layout. Change the Roadmap entry from "the one place status lives" to the full list of work and its status, with an issue's label showing its own stage. Test: `sh scripts/docs/check-links.sh` prints no broken link, and `pnpm --dir web test` still passes.
- [x] 2.2 Add `rules.proposal` to `openspec/config.yaml` (D4). Test: `openspec instructions proposal --change add-issue-parity --json` shows the rule.
- [x] 2.3 Add one line on issues to `AGENTS.md` Conventions, linking `docs/development.md`, and note the issue link in the roadmap's OpenSpec Change column in `docs/roadmap.md` (D4). Make the same status wording change as 2.1 in `AGENTS.md` Conventions, the `docs/roadmap.md` summary and this change's row. In `docs/roadmap.md`, add the row "Report an issue from Agent Office", quoting the owner (D9), with "Not yet proposed", "Planned (owner, 12/23/2026)" and depending on GitHub issue parity. Test: `sh scripts/docs/check-links.sh` prints no broken link. `git grep -n 'one place status lives' -- AGENTS.md docs` prints nothing.

## 3. Acceptance

- [x] 3.1 Run and record in `design.md`:
  - `pnpm --dir web typecheck`
  - `pnpm --dir web test`
  - `sh scripts/docs/test.sh`
  - `sh scripts/docs/check-links.sh`
  - `openspec validate add-issue-parity --strict`

## Hands-On Check (After Merge)

Not tracked: it runs after the archive and merge. Create the labels `planned` and `in progress` (D1) and read them back. Open the repository's New Issue page and check that it offers Bug Report, Request and the security link, and no blank issue other than GitHub's "Maintainers only" one. Don't create an issue. Record what was seen in the archived `design.md`.
