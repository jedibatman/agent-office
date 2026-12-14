Review tier: T2 overall (release workflow and a one-way history rewrite; no service code). Group tiers below.

## 1. Licence (T0)

- [x] 1.1 `LICENSE` (MIT, "Copyright (c) 2026 jedibatman" (D1)); `Cargo.toml` `[workspace.package] license = "MIT"` with `license.workspace = true` in `crates/agent-office/Cargo.toml` and `crates/ao-core/Cargo.toml`; `web/package.json` `"license": "MIT"`. Test: `cargo metadata --format-version 1 --no-deps | jq -r '.packages[].license'` prints `MIT` for both crates; `cargo test` passes.

## 2. Third-Party Notices (T1)

- [x] 2.1 `scripts/release/notices.sh`: writes `THIRD-PARTY-NOTICES.md` from `cargo metadata --format-version 1 --locked --filter-platform aarch64-apple-darwin` (packages reachable from the workspace members through normal dependencies, workspace members left out) and `pnpm --dir web licenses list --prod --json`, plus `vite` and `@vitejs/plugin-vue` from the full `pnpm --dir web licenses list --json` (their helpers land in the bundle); licence texts from each package's `LICENSE*`, `LICENCE*`, `COPYING*`, `NOTICE*` and `UNLICENSE` files, grouped by identical text (a blank file counts as none); a package with none gets `scripts/release/licence-texts/<SPDX id>` with its authors, and the script fails when no template fits (D10). No paths in the output. `--check` writes to a temp file, diffs, and exits 1 when they differ. Test first in `scripts/release/test.sh`, with fake `cargo` and `pnpm` on `PATH` serving fixtures: `notices_list_every_shipped_package`, `notices_print_each_licence_text_once`, `notices_fill_missing_text_from_template`, `notices_name_authors_when_none_given`, `notices_fail_without_text`, `notices_check_fails_when_stale`, `notices_stop_when_a_tool_fails`.
- [x] 2.2 Generate `THIRD-PARTY-NOTICES.md`; delete `web/THIRD-PARTY-NOTICES.md` (its Lucide notice is in the new file). Test: `sh scripts/release/notices.sh --check` exits 0; the entry count equals the Cargo packages the script reaches plus `pnpm --dir web licenses list --prod --json` packages plus `vite` and `@vitejs/plugin-vue`, all counted by the test rather than hard-coded; `include_dir` has its MIT text.

## 3. Release Workflow (T2)

- [x] 3.1 `.github/workflows/release.yml`: a step `Check the third-party notices (notices_are_current)`, gated on `steps.guard.outputs.publish == 'true'`, after the web install and before the build, running `sh scripts/release/notices.sh --check`; the Pack step copies `LICENSE` and `THIRD-PARTY-NOTICES.md` into `agent-office-<version>/`, and its check of the unpacked copy (`release_carries_licence_and_notices`) compares both with the committed files; the push `paths` re-include `THIRD-PARTY-NOTICES.md` after `!**/*.md`, so a notices-only merge still releases. Test: `sh scripts/release/test.sh` passes; a new test there, `workflow_packs_licence_and_notices`, reads the workflow and finds both copies and the check step; `workflow_skips_docs_only_push` finds that `THIRD-PARTY-NOTICES.md` builds.

## 4. Docs and Repo Files (T1)

The check-links tests in 4.1–4.3 pass once groups 1–2 add `LICENSE`, the notices and `notices.sh`; until then those are the only broken links.

- [x] 4.1 `AGENTS.md`: the clean-room rule reduced to never opening, searching or quoting It's code, binary or repository, the 12/4/2026 observation allowance retired (D4), the docs map without `docs/reference/`, and a line that the earlier references were withdrawn on 12/11/2026, so archived changes that name them point at nothing. `openspec/config.yaml` context: the same. `README.md`: licence line, the download line without `gh`, docs map without References. `docs/architecture/README.md` "Why It Exists": no link to `docs/reference/`. `docs/development.md` (Agent instructions bullet): no `docs/reference/`. `openspec/changes/switch-over-trial/tasks.md` 2.7: a note that its source was withdrawn (D4), the task left open for its session to decide. Test: `sh scripts/docs/check-links.sh` exits 0; `git grep -n -E 'docs/reference|it-ux' -- ':!openspec/changes/archive' ':!openspec/changes/open-source-repo'` finds only the withdrawal line in `AGENTS.md` and the trial task's note.
- [x] 4.2 `docs/operations.md`: downloads without a `gh` login (`curl -fLO` from `https://github.com/jedibatman/agent-office/releases/download/...`, versions on the releases page), the release folder's `LICENSE` and notices, and Releasing names the notices check. `docs/development.md`: `notices.sh` in the Tests table and when to rerun it (after a dependency change). `docs/architecture/flows.md` (Release Pipeline): the notices check and the packed files. Test: `sh scripts/docs/check-links.sh` exits 0.
- [x] 4.3 `SECURITY.md`: report privately through GitHub's private vulnerability reporting; what's in scope (the service, CLI, web UI, plugin, release pipeline). `docs/architecture/README.md` Known Gaps: remove "Third-party notices are incomplete". Test: `sh scripts/docs/check-links.sh` exits 0.
- [x] 4.4 `docs/roadmap.md`: a row for `open-source-repo`, then Done on archive with the summary line; `docs/decisions/README.md`: D1–D13. Test: `openspec validate --all --strict`.

## 5. History and Scans (T2; done before the pull request)

- [ ] 5.1 Re-run the rewrite on old `origin/main` as it is at step 6 of D11, if it moved since `35709af`, and rebase this branch onto it; update the Commit Map. Test: `git rev-list --count main` equals the old count; GitVersion gives the same version on both tips.
- [x] 5.2 Run the private folder's `scan.sh` on the new clone (`main`, tags, this branch): no removed path, no replaced string (case-insensitive, messages included), no real local path, gitleaks clean. Record the result here. Result (12/11/2026, at 31260e8, all refs): exit 0; no removed path, no replaced string, no local path, gitleaks clean, 681 commits on `main`.
- [x] 5.3 Full suite on this branch's tip: `cargo test`, `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `sh scripts/release/test.sh`, `sh scripts/release/notices.sh --check`, `sh scripts/docs/test.sh`, `sh scripts/docs/check-links.sh`, `openspec validate --all --strict`. Record results here. Result (12/11/2026, at 0841734, after the branch review fixes and the second rewrite; the next commit only adds a release test case, and `scripts/release/test.sh` passes there too): `cargo test` 644 passed, 0 failed; typecheck exit 0; `pnpm --dir web test` 286 passed; `pnpm --dir web e2e` 215 passed; `design:lint` 0 errors, 16 warnings (unchanged); `scripts/release/test.sh` all passed (21); `notices.sh --check` exit 0; `scripts/docs/test.sh` all passed; `check-links.sh` exit 0; `openspec validate --all --strict` 19 passed.

## 6. Outward Steps Before the Pull Request (owner's yes on one page per D11)

- [ ] 6.1 Back up the old repo (D9) into the backup folder; remove the mirror's remote; `git bundle verify`; check the counts.
- [ ] 6.2 Install the private folder's `pre-push` as `.git/hooks/pre-push` in the old clone and the new one (D6). Test: pushes to a local bare test remote are refused for an old-history branch, a replayed commit carrying a replaced string, and a commit adding `docs/reference/x.md`, and allowed for this branch.
- [ ] 6.3 Freshness gate (old `main` still `35709af`, newest PR 38, run count as backed up), then delete the old repo with a temporary `delete_repo` scope, removed afterwards; read back that `gh repo view` fails.
- [ ] 6.4 Create the new empty private repo and turn Actions off with `gh api -X PUT …/actions/permissions -F enabled=false`; read back `enabled: false`.
- [ ] 6.5 The owner sets both secrets from 1Password (D14); read back their names with `gh secret list`.
- [ ] 6.6 Push `main`, then the 14 tags; read back `git ls-remote`.
- [ ] 6.7 Push this branch and open its pull request; read back.
## 7. After Merge (ticked in a follow-up docs pull request, as earlier changes did)

- [ ] 7.1 Actions on with D7's limits; merge; read back the merge commit and the prerelease (assets, `LICENSE` and notices inside, version above `0.1.0-pre.678`).
- [ ] 7.2 The rest of D7, public, secret scanning and push protection on; read back every setting.
- [ ] 7.3 gitleaks and the removed-material check on a fresh clone of the public repo.

- [ ] 7.4 Clean up the old clone with the owner's yes (D13); delete the last scratch rewrite (deleted once the push is done, per D6).
- [ ] 7.5 Shared session notes: the new slug, the Commit Map, the guard, and how `feat/add-self-update` and `docs/switch-over-trial` move across (`git rebase --onto origin/main 35709af <branch>`; the trial branch drops its table of real It page titles first). Message the `add-self-update` session with the slug and the commit for old `origin/main`.
