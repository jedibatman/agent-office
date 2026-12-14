## Context

`jedibatman/agent-office` was a private repo with 681 commits on `main`, 14 prerelease tags (`v0.1.0-pre.368` to `v0.1.0-pre.678`), 38 pull requests and 14 releases. The public-readiness scan of 12/11/2026 and an independent second scan found:

- **Must go:** three files in `docs/reference/` that described It (first in the first commit), and the deleted design spec (`docs/specs/2026-12-03-agent-office-design.md`), which summarised them.
- **Should go:** It's licence terms; It's internals stated in `docs/architecture/README.md` (the "weight" bullet) and `docs/architecture/runtime.md` (It's ports); the owner's work systems in test fixtures, browser tests and the switch-over plans; the owner's first name in one fixture.
- **Clean:** no secrets (gitleaks over all commits, PR texts, release notes and workflow logs), every commit on the owner's noreply address, no real local paths, no large files.
- **Missing:** a licence, complete third-party notices, and docs that work without a `gh` login.

GitHub keeps every pull request's commits (`refs/pull/*`) after a force-push, so rewriting the repo in place would leave the removed files reachable. The clean history goes into a new repo.

## Global Constraints

- Release numbers come from GitVersion's commit count on `main` (`GitVersion.yml`: ContinuousDelivery, label `pre`), not from tags. Today's tip gives `0.1.0-pre.681` before and after the rewrite. The installed service is `0.1.0-pre.678`; every new release must sort above it.
- The release workflow runs on pushes to `main` that change more than docs, and on `vX.Y.Z` tags; never on pull requests. Its secrets are `MACOS_CODESIGN_P12_BASE64` and `MACOS_CODESIGN_P12_PASSWORD`.
- `scripts/release/prune.sh` deletes the newest-20 overflow of prerelease releases with their tags, so no rule may protect `v*` tags from deletion. The 14 moved tags have no release, so pruning never removes them.
- Clean room (AGENTS.md): never open It's code. Commits unsigned. No absolute local paths in the repo, commits or pages.
- The replacement list names the very words being removed, so it never enters the new repo. It, the rewrite script and the scan script are kept with the backup on this Mac (the private folder), never in the repo, a commit or a page.

## Decisions

- **D1 (12/11/2026, owner): MIT.** One short file anyone understands; every bundled dependency allows it. The independent reviewer preferred MIT OR Apache-2.0 for the patent grant; the owner picked MIT. Copyright line (owner, 12/11/2026, plan page): "Copyright (c) 2026 jedibatman", the GitHub handle, already on every link.
- **D2 (12/11/2026, owner): delete the old repo and recreate it under the same name.** The owner picked this over renaming the old one to an archive. Deleting loses the 38 pull requests, 14 releases, Actions history and open Dependabot alerts on GitHub, so a full backup comes first (D9), and the delete gets its own confirm on the outward-steps page. GitHub's 90-day restore of a deleted repo can't put it back once a new repo holds the name, so the backup is the only record.
- **D3 (12/11/2026, owner): tags only.** The 14 tags move to their rewritten commits; the old releases and tarballs don't. The first public release is this change's merge.
- **D4 (12/11/2026, owner): `docs/reference/` and the design spec leave every commit.** That is all four reference files, `it-ux.md` included (the owner picked dropping it over rewording it), and `docs/specs/2026-12-03-agent-office-design.md`. Archived changes still name these files as plain text; `AGENTS.md` says they were withdrawn. Owner, 12/11/2026 (plan page): It study ends with them. `AGENTS.md` keeps one rule, never open, search or quote It's code, binary or repository; observing It's UI is no longer part of building agent-office, and the observation allowance of 12/4/2026 is retired. The switch-over trial's parity task 2.7 loses its source; its session decides what replaces it.
- **D5 (12/11/2026, owner): replace in every file of every commit,** with `--replace-text`, so fixtures and the tests that read them change together:
  - It's licence terms become "It's licence terms don't fit the owner's long-term use".
  - The "weight" bullet becomes "It runs more machinery than the owner's narrow use needs, and on a loaded Mac it answered slowly."; It's port layout in `runtime.md` becomes "It uses ports in that range."; the reason given against TypeScript on Bun ends at "The owner didn't want it." (added 12/11/2026 after the branch review, under the owner's pick to scrub all of It's internals)
  - Work names become CloudConsole, Secrets Library, Tracker Write, `hydrate.py`, `infra-deploy`, "the team's projects", `example.com` links, "Visitor sign-in", "Staging stays on the private network", `lab-05` and `work-dev-workflow`. "Lab-01" to "Lab-04" stay.
  - The owner's first name in the checks fixture becomes "the owner".
- **D6 (12/11/2026, owner): this Mac's `origin` keeps following the name, guarded.** All worktrees share one `origin`; once the new repo takes the name, a push of any branch made before the rewrite would upload the old history. A `pre-push` hook, installed in the old clone's shared `.git/hooks` and in the new clone, refuses a push when any commit it sends descends from the old first commit (`9f6d545`), adds a path under `docs/reference/` or `docs/specs/`, or matches the private replacement list (case-insensitive) in its message or diff. The content checks catch a replayed branch (rebase, cherry-pick, squash) that carries old text; the trial branch's own commits do. Branches move by replaying their own commits (`git rebase --onto origin/main 35709af <branch>`), then the scan runs on them. Any git or grep error refuses the push. Limits: `--no-verify` or a `core.hooksPath` setting skips the hook (none is set today), a clone elsewhere has none, and it sees only git objects, so pull request texts, release notes and comments are checked by hand before they are posted. The backup mirror's remote is removed, so it can neither push nor be overwritten by a fetch, and the scratch rewrites are deleted once the push is done.
- **D7 (12/11/2026, owner): settings.** Issues on; Projects, Wiki and Discussions off; secret scanning, push protection, Dependabot alerts and security updates, and private vulnerability reporting on, with `SECURITY.md`; fork pull request workflows need approval for all outside contributors; the workflow token is read-only by default and Actions can't create or approve pull requests; only GitHub's actions and the three in use (GitTools, Swatinem, pnpm), pinned by full SHA; a rule on `main` against force-push and deletion; merge commits only; branches deleted on merge. On 12/14/2026, while the repo was still private, the per-owner allow-list blocked even GitHub's own actions (GitHub said every action had to come from a repository the owner owns). The first release run failed at startup and couldn't be retried. Actions now allow all actions with full-SHA pinning required; the per-owner list is tried again once the repo is public (task 7.2), and the manual trigger in [`add-manual-release-run`](../2026-12-14-add-manual-release-run/) started the release instead.
- **D8: keep every commit.** `--prune-empty never --prune-degenerate never`, so `main` keeps all 681 commits and GitVersion's numbering carries on. Verified: the rewritten tip gives `0.1.0-pre.681`, as today.
- **D9: back up before anything outward.** Into a dated folder under a Backups folder in the owner's home folder (owner, 12/11/2026, plan page), outside every repo: a `git clone --mirror` of the old repo (with `refs/pull/*`) with its remote removed, and a `git bundle create --all` of it; every release's assets and notes; the pull requests and issues with their comments and reviews as JSON (`gh`); the Actions run logs; the labels; the Dependabot alerts; the repo, Actions-permission and security settings as JSON; the private folder (replacement list, rewrite and scan scripts, filter-repo's `commit-map` and `ref-map`), copied there before any outward step because the scratch space can be cleared. `git bundle verify` and counts (38 PRs, 14 releases with 2 assets each, 10 labels, 25 runs and their logs, the alerts) close it. Secret values, caches, traffic and stars can't be exported. The owner confirms they hold the signing `.p12` and its password before the delete (they didn't; see D14).
- **D10: notices are generated and checked.** `scripts/release/notices.sh` writes `THIRD-PARTY-NOTICES.md` from `cargo metadata` (packages reachable through normal dependencies from the workspace members, for `aarch64-apple-darwin`; proc-macros reached that way are listed, build and dev dependencies are not) and `pnpm licenses list` (production dependencies plus vite and @vitejs/plugin-vue, whose helpers land in the bundle; the production packages are a superset of what the bundle holds, and the two dev packages come from the full list through a short named list in the script, which fails if either is missing): one entry per package with its version and licence expression, then each distinct licence text once with the packages that use it. A package that ships no licence file gets the standard text for its licence from `scripts/release/licence-texts/<SPDX id>` with its authors as the copyright line (today `include_dir` and `include_dir_macros`, MIT); with no template the script fails. A package with no file and no author gets "the <name> authors" as the copyright line (today `@rolldown/binding-darwin-arm64`, MIT, a build-time native binary that the bundle doesn't hold; found while building, 12/11/2026). The web list follows pnpm's production graph, which reaches build tools through vue-router, and one of them is Apple silicon only, so `--check` holds on the release runner and Apple silicon Macs, not on Intel ones. The file holds no paths, so it is the same on every machine. `notices.sh --check` fails when the committed file differs; the release workflow runs it before building (when it will publish), and since there is no pull request CI, it is in the local checks run before every merge. `THIRD-PARTY-NOTICES.md` is re-included in the workflow's push `paths` after `!**/*.md` (as `plugin/**` is), so a merge that only refreshes the notices after a failed check still builds and ships (review finding F1, 12/11/2026). It folds in `web/THIRD-PARTY-NOTICES.md` (Lucide).
- **D11: the order of outward steps.** Each needs the owner's yes on one page, with a read-back after each:
  1. Back up the old repo (D9).
  2. Install the pre-push hook (D6).
  3. Freshness gate, then delete. Just before the delete, old `main` on GitHub must still be `35709af`, the newest PR number 38 and the run count as backed up; otherwise back up and rewrite again. The other sessions are asked not to push meanwhile. The delete needs the `delete_repo` scope: the owner runs `gh auth refresh -h github.com -s delete_repo` in a browser, and the scope is removed again right after (`-r delete_repo`).
  4. Create a new, empty, private `jedibatman/agent-office` (`gh repo create`, no README), then turn Actions off at once (`gh api -X PUT repos/<repo>/actions/permissions -F enabled=false`) and read back `enabled: false` before any secret or push; `gh repo create` has no flag for it, and with secrets set a push to `main` would publish a release without the licence.
  5. The owner sets the two signing secrets (an agent can't enter them).
  6. Push the rewritten `main`, then the 14 tags (in that order, so the hook doesn't rescan `main` once per tag).
  7. Push this change's branch and open its pull request.
  8. Turn Actions on with D7's limits, then merge, which publishes the first prerelease; check it.
  9. Make the repo public, then apply the rest of D7: the fork-approval setting and the rule on `main` are refused on a private repo without a paid plan, and secret scanning and push protection are free only once public.
  10. Read back everything; gitleaks over the public refs.
  The repo stays private until step 9, so nothing half-done is ever public.
- **D12: the tip lands as this change's pull request** in the new repo, on top of the rewritten `main`. Between steps 6 and 8, `main` has broken links to the removed files; it is private then.
- **D13: the old clone follows the new repo, with the owner's yes.** After the merge: delete its 14 old local tags and fetch the new ones; move the main checkout's `main` to the new `origin/main` (it has no work of its own); delete this session's own old branches. Other sessions' branches and worktrees are left to them.
- **D14 (12/11/2026, owner, signing page): a new signing certificate, its key only in 1Password.** The certificate of 12/6/2026 had its private key only in the old repo's secrets, which can't be read back, so it is replaced. The new one has the same name and type, is valid to 12/8/2036 and has SHA-1 `d4dd2049c64c136a15b4ce9b446431ebec489641`. A test binary signed with its `.p12` through the CI keychain steps on this Mac passed the new requirement and failed the old one. The `.p12` and its password were stored in the owner's 1Password Private vault with the `op` CLI, read back byte for byte, and the local copies deleted. Step 5's secrets are set from 1Password. Nothing shipped checks the old pin; self-update, still to come, reads the committed files. Releases up to pre.678 stay signed with the old certificate.

## Commit Map

filter-repo's `commit-map` maps every old id to its new one; the backup keeps it. The ids other work needs:

| Old | New | What |
|---|---|---|
| `35709af` | `800eace` | `main` at the rewrite (old `origin/main`) |
| `9f6d545` | `4c31cc0` | The first commit |

If old `main` moves before step 6, the rewrite runs again on the new tip, and this table and the branch move with it.

## Interfaces

- **Group 1 (licence) produces** `LICENSE` and the `license` fields; group 2 consumes them (the notices name the project's own licence nowhere, but the tarball packs `LICENSE`).
- **Group 2 (notices) produces** `scripts/release/notices.sh` (`--check` exits 1 when stale, printing a diff) and `THIRD-PARTY-NOTICES.md`; group 3 consumes both in `release.yml`.
- **Group 4 (docs)** consumes the outward order (D11) for `docs/operations.md`.

## Review Focus

- The removed material is gone from every commit and tag (`git log -p --all` greps for each replaced string and removed path, gitleaks), and the replacement list is nowhere in the new repo.
- Every test still passes on the rewritten tip, and the tip after this change.
- The notices list every package in the shipped binary; `--check` really fails when stale.
- The tarball carries `LICENSE` and the notices, and the release still verifies.
- No living doc still sends readers to `docs/reference/`.

## Risks / Trade-offs

- **Deleting is final on GitHub after 90 days.** The backup is the record; it lives only on this Mac.
- **A branch from before the rewrite pushed by mistake.** The hook stops it in this clone; a clone elsewhere (none known) wouldn't have the hook.
- **Old links.** Links to old PRs (`#1`–`#38`) in merge messages now point at the new repo's numbers.
- **Old main moves before the switch.** Re-run the rewrite; the change's branch rebases onto the new tip.
- **Dependency changes and the notices.** A Dependabot security update or any dependency change makes the notices stale, and the release then fails after merge. Rerun `notices.sh` before merging; tests in CI before merge stay a Known Gap.
- **The old clone after the switch.** Its 14 old tags block `git fetch` of the moved ones, and its `main` stays on the old history. D13 cleans it up.

## Assumptions

- No other clone of the repo exists off this Mac.
- The owner has the `.p12` and its password to set the secrets again.
- Nothing downloads old release tarballs (self-update hasn't shipped).

## Open Questions

None. The three left after the decisions page were answered on the plan page (12/11/2026, approved): the copyright line (D1), It's UI notes (D4) and the backup folder (D9).

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| Discovery | Independent subagent, same questions, no answers given | More work names and It internals to scrub; tarball ships no notices; Actions limits and a `main` rule | Folded into D5, D7, D10 |
| 1 | Fresh plan reviewer | M1 a lowercase work name left in a fixture; M2 these plan files quoted removed words and described the references' origin; M3 the guard checked ancestry only (replayed commits, the mirror, earlier rewrites); M4 task 4.1's test couldn't pass; M5 two crates ship no licence file | M1 case-insensitive rule, rewrite rerun, case-insensitive scan; M2 reworded; M3 content checks in the hook, mirror remote removed, scratch rewrites deleted; M4 files named, test scoped; M5 licence-text templates. Minor: counts derived, D9 completed, D13 added, prune note fixed |
| 2 | Same reviewer, confirmation pass | None material. Minor: a `grep` error let a push through; annotated tag messages unscanned; the path check was case-sensitive and skipped merges; D1–D13 in task 4.4 | All fixed in the hook and the scan |

Plan review closed: no further material findings.

| Branch Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 | Four parallel reviewers (T2): scripts and workflow; leaks and guard; fidelity; outward steps | F1 a notices-only change skipped the release (paths filter); a doc still named It's stack; development.md named the removed references; PR text claimed unfinished steps; the private folder lived only in scratch; no freshness gate; Actions-off had no command | F1 paths re-include with test and a MODIFIED Release Workflow delta; stack line added to D5, rewrite rerun (`main` now `800eace`); docs and PR text fixed; private folder backed up; D11 steps 3, 4 and 6 sharpened. Minor: empty folder and blank licence handling, Vite listed, hook refuses on git errors and reads binary-marked text, patterns checked with the system grep, D6 limits named |
