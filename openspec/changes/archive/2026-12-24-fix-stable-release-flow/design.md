## Context

`release.yml` publishes a prerelease for a merge to `main` and a stable release for a pushed `vX.Y.Z` tag. Only the first path has ever run. The owner asked on 12/24/2026 whether everything is in place for `0.1.0`, and then for the three gaps below to be fixed.

### What the Simulation Showed

Run on 12/24/2026 with GitVersion 7.0.2 (the workflow pins `7.0.x`), in scratch clones laid out as `actions/checkout` leaves them (a detached commit, `origin/*` branches, all tags), with GitHub's own variables set, then the real `guard.sh`. The tagged commit also carried a prerelease tag, as every built commit on `main` does.

| Run | Version Today | Guard | Version With D1 |
|---|---|---|---|
| Tag `v0.1.0`, `main` at the tagged commit | `0.1.0` | Publishes | `0.1.0` |
| Tag `v0.1.0`, `main` two commits on | `0.1.1--no-branch-.1` | Refuses | `0.1.0` |
| Tag moved onto a commit not on `main` | Not tried | Not tried | `0.1.1-pre.1`, refused |
| `main` at the tagged commit | `0.1.0` | Leaves it to the tag's run | Unchanged |
| `main` two commits after the tag | `0.1.1-pre.2` | Publishes a prerelease | Unchanged |

## Global Constraints

- Only actions already in the repo's allow-list, at the commits `release.yml` pins.
- `test.yml` has `permissions: contents: read`, names no environment and reads no secret.
- A push to `main` publishes as it does today, `feed` job included.
- No test is skipped, retried or left out to make a run pass.

## Decisions

- **D1: put the tagged commit on a local `main`.** On a tag run, `git checkout -B main` runs before GitVersion. GitVersion then reads the commit by the rules for `main`, and its answer is still checked against the tag. Passed over: taking the version from the tag's name, which would leave nothing to check the tag against.
- **D2: a workflow of its own for the tests.** `test.yml` is called by a tag run and can be started by hand. Started on `main` before tagging, it finds a problem while no tag exists yet. Passed over: steps inside the `release` job, which would run test code beside the signing secrets.
- **D3: stable releases only.** Tests gate a tag, not a merge. A prerelease goes to the owner's own Mac, and gating every merge would slow it from minutes to most of an hour. Known Gaps keeps a line on it.
- **D4: missing or blank notes don't stop a release.** The tag can't be moved, so refusing would waste its number over text that can be edited on GitHub afterwards. `publish.sh` falls back to the generated list and says so in its log.
- **D5: the notes live in `docs/releases/`.** A merge that only adds notes then publishes no prerelease, and the tagged commit carries the notes it was released with.
- **D6: never release older code over newer.** `0.1.0` sorts above every `0.1.0-pre.<n>`, and `0.2.0` above every `0.1.1-pre.<n>` that led up to it. Tagging a commit older than such a prerelease would offer the Macs on it older code, or a schema they are past. On a tag run the guard refuses when a prerelease that sorts below the tag comes from a commit the tag doesn't contain. The check comes after the one for a release already out, so a re-run can still repair the feed.

## Workflow Shape

- `release.yml` gains a job `test` with `if: github.ref_type == 'tag'` and `uses: ./.github/workflows/test.yml`.
- `release` needs `test`, and runs when it succeeded, or when it was skipped on a branch run: `!cancelled() && (needs.test.result == 'success' || (github.ref_type == 'branch' && needs.test.result == 'skipped'))`.
- `feed` needs `release`. Its condition must name a status function too: GitHub's implied `success()` also looks at jobs further back, so a skipped `test` would skip `feed` on every merge. It becomes `!cancelled() && needs.release.result == 'success' && needs.release.outputs.released == 'true'`.
- `test.yml` has two jobs on `macos-15`: `code` (the script tests and link check, format, clippy, `cargo test`, the Swift tests, then the UI's types, unit tests and design lint) and `browser` (Playwright, in two parts at once). Three Macs in all, since GitHub sometimes assigns none: the `feed` job of 12/24/2026's `0.1.0-pre.1218` failed that way.

## Risks

- **The suites have never run on GitHub's Macs.** They are slower than the owner's, and some tests are timed. The first run is the rehearsal after the merge (below), before any stable tag. What fails there is fixed before `v0.1.0`.
- **A failed test leaves a tag with no release.** Re-run the failed jobs when the cause is the runner. When it is the code, use the next patch number. Reusing the number means deleting the tag, as an admin, before the fix merges: a merge while the tag stands publishes `0.1.1-pre.<n>`, which sorts above `0.1.0`, so Macs on it would never be offered it.
- **A tag run's path can't be tested before the merge.** Calling `test.yml` from `release.yml`, `release` starting after a success, and D1 on a real checkout first run on GitHub. A run of `release.yml` started by hand on a prerelease's tag takes all of it and then stops at the guard, so it is the rehearsal after the merge.
- **A prerelease can overtake the stable release.** A merge while the tag's run waits publishes `0.1.1-pre.<n>`. A Mac that gets that first stays on prereleases and never sees `0.1.0`. The steps say to hold merges until the release is out.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| Plan 1 (12/24/2026) | Fresh reviewer, who also checked GitHub's docs on skipped jobs, conditions and called workflows | 1: the tagging steps tagged `origin/main` with no fetch, so an older commit without its notes could be released. 4 minor: no rehearsal of a tag run, reusing a tag's number, blank notes, Release Workflow too strong | All applied: fetch, check the notes and tag the tested commit by its SHA; the rehearsal; when a number can be reused; "missing or blank" throughout; Release Workflow modified |
| Branch (12/24/2026, `e53c074d`, T2) | Four fresh reviewers, each in its own copy | 1, from one of the four: a merge between testing and tagging lets `0.1.0` put older code on Macs that run a newer prerelease. 9 distinct minor: the suite check missed skipped or shortened suites (all four), the real notes folder was untested, a prerelease can overtake the stable release, wording in the notes and steps, three docs behind the code | All applied: D6 in the guard with its test, and a check in the steps; whole-line suite checks that refuse any skip; the notes corrected; the docs brought up to date. Two browser parts instead of three, and one `code` job, after the reviewers found release jobs that never got a Mac |
| Confirmation 1 (`a01883d0`) | A fresh reviewer | 1: D6's check looked only at prereleases of the tag's own number, so `0.2.0` could still replace a newer `0.1.1-pre.<n>`. 2 minor: a step that couldn't show whether only docs merged; the check missing from the summaries | All applied: every prerelease that sorts below the tag counts, with tests for a minor version and for a later prerelease; the step lists files |
| Confirmation 2 (`650db8f5`) | The same reviewer | None. 1 minor: a failing `git tag` inside the loop would have let the guard publish | Applied, with a test. No further material findings |

## Validation

12/24/2026, on the owner's Mac. Nothing here has run on GitHub yet.

- Every command in `test.yml` passed from a fresh checkout of `e53c074d`, with the browser tests in three parts. They passed again after `main` was merged in (`c5534136`), in the two parts the workflow now uses: 994 Rust, 519 UI unit and 514 browser tests, plus the Swift tests, format, clippy, type check and design lint. Later commits change only the guard, its tests and docs.
- `sh scripts/release/test.sh`, `sh scripts/docs/check-links.sh` and `openspec validate fix-stable-release-flow --strict` pass on the last commit, and both workflow files parse as YAML.
- The real guard, on a copy of the repo, refused `v0.1.0` on the commit of `0.1.0-pre.1201`, since `0.1.0-pre.1218` came later, and accepted it on the newest commit.

### On GitHub After the Merge

- The merge (`cb3ce477`) published `0.1.0-pre.1240` and its update feed, with `test` skipped.
- The first rehearsal, on that prerelease's tag, stopped in the tests on 12/24/2026. The format check failed because GitHub's `stable` Rust was 1.100.1 and the owner's 1.90.0. Both browser jobs were cancelled after 15 minutes without a Mac. Nothing was built or published, as a failed test should do.
- The follow-up's own runs of `test.yml` waited through three cancelled tries for a Mac, then found tests that had only ever passed on the owner's Mac. One Swift test didn't compile with GitHub's older Swift, and five browser tests, two in the first run and three in the second, raced a slower machine. Page loads took 215 ms at the 95th percentile against a limit of 200 ms meant for an idle Mac. The tests are fixed, on GitHub the limit is 500 ms, and a failed browser test is tried twice more there. The third run (`d3f5cc99`) passed every suite with no retries. Two more tests that failed on the owner's Mac when slowed down were fixed after it.
- The follow-up pins the Rust version and runs every suite in one job, which changes D2's workflow shape above.
- The follow-up merged as `c2871071` and published `0.1.0-pre.1253`. The second rehearsal, on that prerelease's tag, passed every suite, worked out the version as `0.1.0-pre.1253`, and was refused by the guard because only a `vX.Y.Z` tag publishes. D1's own case, a tag that `main` has moved past, hasn't come up on GitHub: `main` was still at the tagged commit both times.
- `v0.1.0` was tagged on `c2871071` on 12/24/2026. Its run passed every suite, 515 browser tests among them with no retries, then built, signed and published the release with the notes in `docs/releases/0.1.0.md`. The `feed` job was cancelled twice for lack of a Mac, so the update feed named `0.1.0` about 37 minutes after the release was published. Both channels then named it, and the owner's Mac updated itself from `0.1.0-pre.1253` to `0.1.0` and now follows the stable channel.
