## Why

Work in this repo is planned as OpenSpec changes and tracked on the roadmap (`docs/roadmap.md`, "the one place status lives"). GitHub issues play no part: the repo has none, no issue templates and no pull request template, and nothing says how an issue would relate to a change. The `personal-dev-workflow` skill already says a GitHub issue is optional and, when one exists, the change's proposal and its PR link to it. But the repo has nowhere for an issue to start from, so a bug found in passing has no low-cost home. On 12/18/2026 the narrow top bar, found during a hands-on check, needed either a full OpenSpec change or a free-form issue with nothing to shape it.

The owner wants parity between the two: a bug or request can start as a GitHub issue shaped like the start of an OpenSpec proposal. The change that picks it up links back to it, and merging the change's PR closes it. Issues are also the repo's public front door: anyone can report something there and see where it stands.

## What Changes

- **Two issue forms** in `.github/ISSUE_TEMPLATE/`, each asking for what an OpenSpec proposal's Why and What Changes need:
  - `bug.yml`: what happened, how to see it, what you expected, the version, the area, evidence.
  - `request.yml`: the problem, what you want, what done looks like, the area.

  Each applies its label: `bug` or `enhancement`. They are worded for people outside the project, and their file names and field ids stay fixed so a link can open a form with its text fields filled in.
- **`config.yml`** turns off blank issues (maintainers still see the option; GitHub always shows it to them) and links security reports to GitHub's private vulnerability reporting, as `SECURITY.md` says.
- **A pull request template** (`.github/pull_request_template.md`) with one fixed set of the sections recent PR descriptions have used: what changed and why, the OpenSpec change, how it was tested, later work, after merge. It also has a `Closes` line for an issue.
- **The links run both ways:**
  - A proposal names its issue in Why. `openspec/config.yaml` gains a proposal rule, so `openspec instructions` tells agents to do this.
  - The PR closes the issue.
  - A roadmap row whose change is "Not yet proposed" can link its issue in the OpenSpec Change column.
- **Status on issues.** Two new labels, `planned` and `in progress`, show where an issue stands; the merge closes it. The roadmap stays the full list of work.
- **A roadmap row** for reporting an issue from inside Agent Office, which is its own later change.
- **Docs.** `docs/development.md` Conventions gets an Issues entry, including how an agent files one from the command line, and the table mapping each form's areas to spec capabilities. `AGENTS.md` gets one line, and `docs/roadmap.md` describes the column's new use. All three stop calling the roadmap "the one place status lives": it is the full list of work and its status, and an issue's label shows its own stage.
- **A unit test** keeps the forms, the area table and the PR template in step (`web/src/repo/issueForms.test.ts`).

## Capabilities

### New Capabilities

None. This changes how the repo is worked on, not what Agent Office does, so it has no spec delta (`skip_specs`), like `add-conceptual-architecture`.

### Modified Capabilities

None.

## Impact

- **New files:**
  - `.github/ISSUE_TEMPLATE/bug.yml`
  - `.github/ISSUE_TEMPLATE/request.yml`
  - `.github/ISSUE_TEMPLATE/config.yml`
  - `.github/pull_request_template.md`
  - `web/src/repo/issueForms.test.ts`
- **Changed:**
  - `openspec/config.yaml`
  - `docs/development.md`
  - `docs/roadmap.md`
  - `AGENTS.md`
- No product code, service, CLI, plugin or schema change. The `personal-dev-workflow` skill lives outside this repo and already matches. If its wording should change, that is the owner's edit, noted in the design.
