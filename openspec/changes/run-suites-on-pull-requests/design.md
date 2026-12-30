## Context

`test.yml` runs every suite in one job on `macos-15`, for a stable tag or when started by hand. A pull request runs nothing.

### What the Linux Trial Showed (12/30/2026)

Run in an Ubuntu 24.04 container on the owner's Mac (arm64, held to 4 CPUs, not root), from a copy of `origin/main` at `6fee0fa6`. **It has not run on GitHub.**

| Suite | As the Code Is Today | With the Trial's Patch |
|---|---|---|
| Release scripts, docs scripts, format | Pass | Pass |
| UI build, types, unit tests (521), design lint | Pass | Pass |
| `cargo clippy`, `cargo build` | Don't compile: `getpeereid`, and `getxattr` with macOS's arguments | Pass |
| `cargo test` | Doesn't compile | Pass, with 10 tests ignored; about 4 minutes from cold |
| Browser tests (578) | Can't start without the build. With only the compile fixes, 6 failed on text widths | 577 pass and 1 skipped, no retries; 11 to 16 minutes |
| Notices check | Fails: its list names a build tool made only for Apple silicon | Not run on Linux |
| Swift tests | Not tried: Mac only | Not run on Linux |

Clippy also passes for x64 Linux, GitHub's kind, by cross-compiling. No test and no browser has run on x64.

With the trial's patch, clippy and the `liveness` and `service` tests pass on the Mac. The full Mac suite hasn't been run with it. The trial used one code path for the peer check, which Q2 now advises against.

## Global Constraints

- The runner is `ubuntu-24.04`, never `ubuntu-latest`, which GitHub now lists as 26.04.
- Only actions `release.yml` already uses, at the commits it pins. The repo's settings refuse others.
- `pr.yml` has `permissions: contents: read`, names no secret and no environment, and never uses `pull_request_target`.
- `test.yml` and `release.yml` don't change. `test.yml` keeps exactly one job, as `workflow_tests_run_every_suite` requires.
- On the Mac, no installed behaviour changes. Code for Linux sits behind `cfg` and exists for the tests.
- A test is ignored on Linux only when it needs a macOS tool or font, and the reason stands beside it.
- Each bullet of Sensitive Paths holds one path in backticks and nothing else in backticks: the review-tier script reads every backticked word in a list row as a path.

## Decisions

Planning decisions, 12/30/2026. The owner's choices are under Open Questions.

- **D1: a workflow of its own.** The Linux job goes in `pr.yml`, not in `test.yml`. `test.yml` is what a stable release waits for, and its test holds it to one job on one Mac. Passed over: running `test.yml` on pull requests, which would leave them waiting for a Mac that often never comes; and running both with the Mac's result ignored, which would put a red mark on good pull requests and teach everyone to look past it. This revisits D3 of `fix-stable-release-flow`, which left merges untested because the suite then took most of an hour on a Mac. Merges to `main` still publish without tests; what is new is a check before them.
- **D2: one job, every step runs.** Each step after the caches has `if: ${{ !cancelled() }}`, as in `test.yml`, so one run shows everything that fails. One job also means one name, `Linux suites`, if it becomes a required check.
- **D3: no path filter on the trigger.** GitHub leaves a required check that a filter skipped waiting for good, which would block the pull request.
- **D4: a guard that reads the same table.** `scripts/release/test.sh` takes the suites from the Tests table for both workflows through one helper, so a new suite has to be added to both or left out on purpose.
- **D5: Linux code is for tests, and small.** Three functions get a Linux twin: `peer_uid` (Q2), `is_held` and `quarantined`. `TAR` names `bsdtar` there, since macOS's `tar` is bsdtar and the tests use its options.
- **D6: the Linux `is_held` tries a shared lock for an instant.** macOS's `F_GETLK` sees a `flock` lock; Linux's doesn't. The Linux twin can therefore, very rarely, refuse a service that starts at that same moment, which the Mac's never does. That is acceptable in tests, and a comment says so. The Lock-Based Status requirement describes the Mac and stays.
- **D7: ignore ten tests on Linux, don't rewrite them.** They run `plutil`, `PlistBuddy`, `xattr` or `chflags`, and check things only a Mac has. `#[cfg_attr(not(target_os = "macos"), ignore = "...")]` keeps them compiled there and running on the Mac.
- **D8: Roboto as the runner's default font.** The layout tests measure text. Ubuntu's default font is much wider than the Mac's, and six tests failed with it. Of the three fonts tried, Liberation Sans and Inter each failed two of the eight sensitive tests and Roboto failed one. That one, `resize_that_rewraps_the_page_keeps_a_sent_thread_in_sight`, needs text that rewraps at an exact width, so it is skipped off the Mac.
- **D9: the reconnect test checks the words.** `quiet_sessions_prints_one_line_each` builds its expected message by calling the function under test, so both sides go empty together. It will check the literal opening, `agent-office reconnect for session session-b.`, and then the other fields.

## Interfaces

| Group | Consumes | Produces |
|---|---|---|
| 1 Same-User Check | Nothing | `peer_uid(fd: RawFd) -> Option<u32>` on both systems; `None` when the user can't be read |
| 2 Rust Suite on Linux | Group 1, without which the crate doesn't compile on Linux | `cargo clippy` and `cargo test` that pass on Linux; `TAR`, used by the tests' `fake_release` too |
| 3 Reconnect Message Test | Nothing | Nothing |
| 4 Pull Request Workflow | Group 2's passing suites; the Tests table | The check named `Linux suites`; the tests `workflow_pr_runs_every_linux_suite` and `workflow_pr_holds_no_secret` |
| 5 Sensitive Paths | Q3's answer | The section the review-tier script reads |
| 6 Docs | Everything above as built | Nothing |

## Review Focus

- **`auth.rs`:** can any peer get in that couldn't before? On the Mac, is the function unchanged (Q2, option A)?
- **The twins:** does any `cfg` change what the Mac builds? Compare the Mac's side with `origin/main`.
- **`pr.yml`:** can a pull request from a fork reach a secret or write anything? Can a step be skipped, or fail without failing the job?
- **Ignored tests:** is each one really unable to run on Linux, and does it still run on the Mac?
- **Sensitive Paths:** does the script read exactly the paths meant, and no stray word?

## Open Questions

Each is the owner's. None is decided here.

### Q1. Should `Linux suites` Be a Required Check on `main`?

**What happens today.** The ruleset "Protect main" stops only force-pushes and deleting the branch. Nothing has to pass before a merge. `personal-dev-workflow` opens a pull request after your approval and merges it at once with `gh pr merge --merge`. Its rule is that in a repo with checks it waits for them to be green, so it should start waiting once `pr.yml` exists. That is an instruction an agent follows, not something GitHub enforces.

**What each option changes.**

- **A. Leave it advisory.** Agents wait for green because the workflow says so. You can still merge past a red or slow check.
- **B. Require it as soon as it has run once.** GitHub refuses any merge until it is green. The ruleset has no bypass, so that binds you too. It also ends direct pushes to `main`; there have been none since the repo went public on 12/14/2026.
- **C. Advisory first, then required after ten pull requests in a row with no false failure.** The same end as B, after a trial.

**Recommendation: C.** The check has never run on GitHub, and its browser tests are timed. When the full suite first ran on GitHub's Macs, five browser tests failed because the machine was slower. If that happens under B, every merge stops until someone fixes the tests or edits the ruleset. Under A nothing ever makes sure that an agent waited, and a forgotten rule is how a broken merge would slip through. C gets B's guarantee once there is evidence that a red mark means a real fault.

- **Cost:** for the first ten pull requests a merge can still slip past a red check, and someone has to remember to switch it on. A roadmap row will hold that.
- **What would change my mind:** an agent merging past a red check during the trial means requiring it at once. More than one false failure in ten means fixing the tests first.
- **Unknown:** how often it fails for no good reason on GitHub, and how long it takes there. My estimate is 18 to 25 minutes or more.
- Adding the rule is a change to GitHub's settings and needs its own yes from you when the time comes. If you ever need past it, you can edit the ruleset, since you own the repo.

### Q2. Should the Mac Keep Its Own Code for the Same-User Check?

**What happens today.** When something connects to the service's socket, `auth.rs` asks macOS which user it is (`getpeereid`) and refuses anyone but you. Linux has no such call, so the code doesn't compile there.

**What each option changes.**

- **A. Leave the Mac's function as it is and add a Linux twin** beside it, which asks Linux's own way (`SO_PEERCRED`). The Mac app's check doesn't change at all.
- **B. One path for both,** through the networking library's `peer_cred()`. The code is shorter and loses its one block of unsafe code, but the check on your Mac changes.

**Recommendation: A.** This check guards everything agents can do through the socket, and the reason for touching it is a test runner, not a fault. B also turned out to change what the Mac does. On macOS the library asks for the caller's process id first, and gives up when that fails. I tested this on your Mac: for a client that sends its request and closes before the service accepts it, `getpeereid` still names the user and the process id lookup fails. Today that request is let in and handled; with B it would be refused. That could lose a request from a hook that is stopped just after sending.

- **Cost:** about 15 more lines, a second small block of unsafe code, and a Mac path that the Linux check never runs. The Mac's path is tested by the full Mac suite, before this merges and before each stable release.
- **What would change my mind:** if Agent Office were ever to run on Linux as a product, or if the library stopped asking for the process id, one path would be better.
- **Unknown:** how often a client really closes that early. I showed that it can happen, not that it does. The trial itself used B, and its `service` tests passed on the Mac, so those tests don't cover this case.

### Q3. Which Files Always Get the Full Review?

**What happens today.** A script gives each change a lowest review tier from the files it touches. T1 gets one reviewer, T2 four, T3 six and your approval. The script already treats workflows, migrations and `macos/signing/` as T3. It doesn't know which files are sensitive here, so it rated `add-report-charts` and `add-code-blocks` T2, though both were judged T3 at the time because they changed how agent-written content becomes HTML.

**What each option changes.** I ran the script over the last 40 merges (12/14 to 12/29/2026) with each list. It rates 7 of them T3 with no list.

| Option | List | T3 of 40 | More Than Today |
|---|---|---|---|
| A. No list | None | 7 | 0 |
| B. Short list | Below | 10 | 3 |
| C. Broad list | B, and all report, code and mock-up drawing, the browser API, unattended runs, all release scripts and the notifier | 17 | 10 |

The short list:

| Risk | Paths |
|---|---|
| Agent-written content becoming HTML, and the page's security policy | `web/src/report/sanitize.ts`, `crates/agent-office/src/service/shell.rs` |
| Who may use the socket and the browser pages | `crates/agent-office/src/service/auth.rs`, `crates/agent-office/src/service/browser_auth.rs` |
| Installing and updating the app | `crates/agent-office/src/update/`, `crates/agent-office/src/launchd.rs`, `crates/agent-office/src/signing.rs` |
| Publishing a release | `scripts/release/feed.sh`, `guard.sh`, `prune.sh` and `publish.sh` in the same folder |

**Recommendation: B.** It catches both changes the script missed, and each file on it is one where a small mistake reaches past a page: to another user's access, to your installed app or to a published release. The three more it would have raised are `add-code-blocks` (reviewed as T3 anyway), `fix-menu-reinstall-race`, one call in the installer that was reviewed as T1, and `name-design-citations`, which changed almost nothing but comments across 54 files. So one of the 40 would have been plain waste, and one arguable. C would have more than doubled the T3 reviews, mostly for layout work in `ReportView.vue` and similar files.

- **Cost:** about one more six-reviewer round in every 13 merges, in place of one or four reviewers, and your approval on each. Over these 40 that is 12 more reviewers, 5 each for the two T1 changes and 2 for the T2, and a verifier for each T1.
- **What would change my mind:** a bug that gets past review in a file C has and B doesn't, such as the unattended runner, means adding that file. A second needless T3 for comment-only edits means changing the script, not the list.
- **Unknown:** 40 merges in under three weeks were mostly feature work, so the next 40 may differ.

### Q4. Should a Pull Request That Changes Only Docs Run Everything Too?

**What happens today.** A docs pull request merges at once. Of the last 40 merges, 10 changed only docs.

**What each option changes.**

- **A. Run everything on every pull request.** A docs change waits as long as a code change, about 18 to 25 minutes by my estimate.
- **B. Skip the Rust and browser steps when only docs changed.** A docs change waits a minute or two.

**Recommendation: A, to begin with.** An agent does the waiting, not you, and the runner is free. B needs a rule for what counts as docs. `release.yml` has one, but it doesn't fit here: it counts `docs/development.md` as docs, which a web test and the release script tests both read. A wrong rule would show a green check for something that never ran. The guard in `scripts/release/test.sh` can also stay strict, with no step ever skipped.

- **Cost:** docs changes land up to half an hour later, and their sessions stay open that long.
- **What would change my mind:** if docs merges that wait start holding up other work, B is a small follow-up.
- **Unknown:** the real time on GitHub.

## Overlap

Checked on 12/30/2026 with `git diff --stat origin/main...feat/require-recommendation-reasons`. There are no open pull requests.

| Shared File | What Each Does | Risk |
|---|---|---|
| `crates/agent-office/tests/cli.rs` | They add two tests near lines 2196 and 2337; this changes one at line 1378 | None expected: different places |
| `docs/architecture/flows.md` | They change Publish and the comment table; this changes Release Pipeline | None expected: different sections |
| `docs/roadmap.md`, `docs/decisions/README.md`, `openspec/specs/agent-socket-api/spec.md` | Both change them when archived; the spec requirements differ | A small text conflict at most |

**Merge order: theirs first.** It is built and its checks are ticked, and nothing in it needs this change. Then merge `main` here and run the Linux browser suite again, because their change adds a line to option cards and new browser tests, which have never met Linux's font.

## What Only GitHub Can Prove

These can't be checked before the push, and none is claimed until a run shows it:

- that the workflow file is accepted, and each pinned action runs on `ubuntu-24.04`;
- that the tests and Chromium pass on x64, and at the speed of GitHub's runner;
- that the runner's packages (`libarchive-tools`, `fonts-roboto-unhinted`, Playwright's own) install, and the font step takes effect;
- how long it takes, and whether a new push cancels the old run.

The pull request for this change is the first run: GitHub runs `pr.yml` from the pull request itself. **If that run fails,** nothing is blocked, since the check isn't required, but the pull request stays open and isn't merged. The fix goes on the branch as a new commit, which starts a new run. A fault in the setup is fixed in `pr.yml`. A test that is only too slow gets a wait that fits, never a skip. After three failed rounds the owner is asked whether to go on or to merge with the browser tests left out for now.

## Assumptions

- The product stays macOS only. Nothing here promises that the service works on Linux.
- Standard Linux runners stay free for public repos.
- `personal-dev-workflow` keeps its rule to wait for green checks. It lives outside this repo and isn't changed here.

## How to Run It on Linux

In a throwaway container from `ubuntu:24.04` named `ao-pr-check`, as a user that isn't root: install `build-essential`, `git`, `curl`, `jq`, `lsof`, `procps`, Node 24, the pinned pnpm and rustup; copy the repo in with `git bundle`, never by mounting the checkout; then run each `run:` line of `pr.yml` in order, with its `env`. Remove the container by its name afterwards.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| Plan | Pending: a fresh reviewer, started by the session that owns this change | | |
