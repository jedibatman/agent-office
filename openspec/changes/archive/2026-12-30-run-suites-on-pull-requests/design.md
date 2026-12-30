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

With the trial's patch, clippy and the `liveness` and `service` tests pass on the Mac. The full Mac suite hasn't been run with it. The trial used one code path for the peer check (Q2's option B).

A `test.only` left behind makes the browser suite run that test alone and pass, on GitHub too. The UI unit tests don't have this hole: Vitest refuses `only` when `CI` is set, as GitHub sets it. Tried on 12/30/2026: with a stray `it.only`, `pnpm --dir web test` fails under `CI=true` and passes without it.

## Global Constraints

- The runner is `ubuntu-24.04`, never `ubuntu-latest`, which GitHub now lists as 26.04.
- Only actions `release.yml` already uses, at the commits it pins. The repo's settings refuse others.
- `pr.yml` has `permissions: contents: read`, names no secret and no environment, and never uses `pull_request_target`.
- `test.yml` and `release.yml` don't change. `test.yml` keeps exactly one job, as `workflow_tests_run_every_suite` requires.
- On the Mac, no installed behaviour changes. Code for Linux sits behind `cfg` and exists for the tests.
- A test is ignored on Linux only when it needs a macOS tool or font, and the reason stands beside it.
- Each bullet of Sensitive Paths holds one path in backticks and nothing else in backticks: the review-tier script reads every backticked word in a list row as a path.

## Decisions

Planning decisions, 12/30/2026. The owner's choices are under Owner's Decisions.

- **D1: a workflow of its own.** The Linux job goes in `pr.yml`, not in `test.yml`. `test.yml` is what a stable release waits for, and its test holds it to one job on one Mac. Passed over: running `test.yml` on pull requests, which would leave them waiting for a Mac that often never comes; and running both with the Mac's result ignored, which would put a red mark on good pull requests and teach everyone to look past it. This revisits D3 of `fix-stable-release-flow`, which left merges untested because the suite then took most of an hour on a Mac. Merges to `main` still publish without tests; what is new is a check before them.
- **D2: one job, every step runs.** Each step after the toolchain has `if: ${{ !cancelled() }}`, as in `test.yml`, so one run shows everything that fails. One job also means one name, `Linux suites`, if it becomes a required check.
- **D3: no path filter on the trigger.** GitHub leaves a required check that a filter skipped waiting for good, which would block the pull request.
- **D4: a guard that allows only what it knows.** `scripts/release/test.sh` takes the suites from the Tests table for both workflows through one helper, so a new suite has to be added to both or left out on purpose. For `pr.yml` it also checks the workflow's shape against a short list of what may be there, refuses anything else, and requires the `pull_request:` trigger and the `permissions` block. A list of forbidden settings would miss the next one: the first draft's guard passed with a path filter, an empty matrix and a shell that hides failures. What may be there:
  - top level: `name`, `on`, `concurrency`, `permissions`, `env`, `jobs`;
  - `on`: a bare `pull_request:` and a bare `workflow_dispatch:`, with nothing under either;
  - `env`: `DO_NOT_TRACK` and `AO_LOAD_LIMIT_MS`, so nothing can unset `CI`, which the `only` checks need;
  - `jobs`: exactly one, with `name: Linux suites`, `runs-on: ubuntu-24.04`, `timeout-minutes` and `steps`;
  - a step: `name`, `if: ${{ !cancelled() }}`, `uses`, `with` and `run`.
- **D5: Linux code is for tests, and small.** Three functions get a Linux twin: `peer_uid` (Q2), `is_held` and `quarantined`. `TAR` names `bsdtar` there, since macOS's `tar` is bsdtar and the tests use its options.
- **D6: the Linux `is_held` tries a shared lock for an instant.** macOS's `F_GETLK` sees a `flock` lock; Linux's doesn't. The Linux twin can therefore, very rarely, refuse a service that starts at that same moment, which the Mac's never does. That is acceptable in tests, and a comment says so. The Lock-Based Status requirement describes the Mac and stays.
- **D7: ignore ten tests on Linux, don't rewrite them.** They run `plutil`, `PlistBuddy`, `xattr` or `chflags`, and check things only a Mac has. Nothing on GitHub runs them, or the Swift tests, before a merge publishes its prerelease, so the rule to run the Mac suite by hand before merging stays for changes to Mac code. `#[cfg_attr(not(target_os = "macos"), ignore = "...")]` keeps them compiled there and running on the Mac.
- **D8: Roboto as the runner's default font.** The layout tests measure text. Ubuntu's default font is much wider than the Mac's, and six tests failed with it. Of the three fonts tried, Liberation Sans and Inter each failed two of the eight sensitive tests and Roboto failed one. That one, `resize_that_rewraps_the_page_keeps_a_sent_thread_in_sight`, needs text that rewraps at an exact width, so it is skipped off the Mac.
- **D9: the reconnect test checks the words.** `quiet_sessions_prints_one_line_each` builds its expected message by calling the function under test, so both sides go empty together. It will check the literal opening, `agent-office reconnect for session session-b.`, and then the other fields.
- **D10: no caches.** GitHub shows a pull request's cache only to that pull request, or to all when it was saved on `main`, where `pr.yml` doesn't run. The last 20 pull requests merged 5 to 20 seconds after they opened, so nearly every run would be a first run: it would find no cache, then spend time saving one and take room from the release workflow's. The cost is that a second push to the same pull request compiles again; in the trial, `cargo test` took about a minute longer from cold (244 s against 185 s). Caches come back if pull requests start to take several pushes each, or if `pr.yml` ever runs on `main` too.

## Interfaces

| Group | Consumes | Produces |
|---|---|---|
| 1 Same-User Check | Nothing | `peer_uid(fd: RawFd) -> Option<u32>` on both systems; `None` when the user can't be read |
| 2 Rust Suite on Linux | Group 1, without which the crate doesn't compile on Linux | `cargo clippy` and `cargo test` that pass on Linux; `TAR`, used by the tests' `fake_release` too |
| 3 Reconnect Message Test | Nothing | Nothing |
| 4 Pull Request Workflow | Group 2's passing suites; the Tests table | The check named `Linux suites`; the tests `workflow_pr_runs_every_linux_suite`, `workflow_pr_guard_refuses_a_weaker_check` and `workflow_pr_holds_no_secret` |
| 5 Sensitive Paths | Q3's answer | The section the review-tier script reads |
| 6 Docs | Everything above as built | Nothing |

## Review Focus

- **`auth.rs`:** can any peer get in that couldn't before? On the Mac, is the function unchanged (Q2, option A)?
- **The twins:** does any `cfg` change what the Mac builds? Compare the Mac's side with `origin/main`.
- **`pr.yml`:** can a pull request from a fork reach a secret or write anything? Can a step be skipped, or fail without failing the job?
- **Ignored tests:** is each one really unable to run on Linux, and does it still run on the Mac?
- **Sensitive Paths:** does the script read exactly the paths meant, and no stray word?

## Owner's Decisions

Approved by the owner on 12/30/2026, on version 1 of the plan page. Each answer is the recommended one; the reasoning is kept below as it was put to the owner.

| Question | Answer |
|---|---|
| Q1. Required check on `main` | C: advisory first, then required after ten runs in a row with no false failure. Switching it on needs its own yes |
| Q1's companion: branches up to date with `main` | Off |
| Q2. The same-user check | A: the Mac's function stays as it is, with a Linux twin beside it |
| Q3. Sensitive paths | B: the short list |
| Q4. Docs-only pull requests | A: they run everything |

### Q1. Should `Linux suites` Be a Required Check on `main`?

**What happens today.** The ruleset "Protect main" stops only force-pushes and deleting the branch. Nothing has to pass before a merge. `personal-dev-workflow` opens a pull request after your approval and merges it at once with `gh pr merge --merge`; the last 20 merged 5 to 20 seconds after they opened. Its rule is that in a repo with checks it waits for them to be green, so it should start waiting once `pr.yml` exists. That is an instruction an agent follows, not something GitHub enforces.

**What each option changes.**

- **A. Leave it advisory.** Agents wait for green because the workflow says so. You can still merge past a red or slow check.
- **B. Require it as soon as it has run once.** GitHub refuses any merge until it is green. The ruleset has no bypass, so that binds you too. It also ends direct pushes to `main`; there have been none since the repo went public on 12/14/2026.
- **C. Advisory first, then required after ten runs in a row with no false failure.** The same end as B, after a trial. A false failure is a red run that wasn't the change's fault: it passes when run again as it is, or the runner was to blame. One of those starts the count again.

**Recommendation: C.** The check has never run on GitHub, and its browser tests are timed. When the full suite first ran on GitHub's Macs, five browser tests failed because the machine was slower. If that happens under B, every merge stops until someone fixes the tests or edits the ruleset. Under A nothing ever makes sure that an agent waited, and a forgotten rule is how a broken merge would slip through. C gets B's guarantee once there is evidence that a red mark means a real fault.

- **Cost:** until the count is reached, a merge can still slip past a red check, and someone has to remember to switch it on. A roadmap row will hold that.
- **What would change my mind:** an agent merging past a red check during the trial means requiring it at once. If the count keeps starting again, the tests need fixing before the check is required.
- **Unknown:** how often it fails for no good reason on GitHub, and how long it takes there. My estimate is 18 to 25 minutes or more.
- Adding the rule is a change to GitHub's settings and needs its own yes from you when the time comes. If you ever need past it, you can edit the ruleset, since you own the repo.

**Its companion setting: must a branch also be up to date with `main`?** Without it, two pull requests can each be green and still break `main` together, because each was tested without the other. This can happen today too. With it, every merge makes all other open pull requests out of date, and each must take in `main` and run again before it can merge.

**Recommendation: leave it off,** also once the check is required. You often have several sessions merging: 10 pull requests on 12/23 and 9 on 12/24. With the setting they could only land one after another, so ten would take about four hours of waiting at my estimate of 25 minutes a run. That is a high price for a rare clash, and the workflow already checks for overlapping files right before it pushes.

- **Cost of leaving it off:** a clash of that kind is found only after both have merged, by the next pull request's run, and its prerelease is already out.
- **What would change my mind:** it happening even once. The first step then would be to run `pr.yml` on `main` after each merge, which finds a clash within one run and makes nobody wait.
- **Unknown:** whether it has happened already. Nothing tested `main` after most merges, so there is no record.

### Q2. Should the Mac Keep Its Own Code for the Same-User Check?

**What happens today.** When something connects to the service's socket, `auth.rs` asks macOS which user it is (`getpeereid`) and refuses anyone but you. Linux has no such call, so the code doesn't compile there.

**What each option changes.**

- **A. Leave the Mac's function as it is and add a Linux twin** beside it, which asks Linux's own way (`SO_PEERCRED`). The Mac app's check doesn't change at all.
- **B. One path for both,** through `peer_cred()` in Tokio, the networking library the service already uses. The code is shorter and loses its one block of unsafe code, but the check on your Mac changes.

**Recommendation: A, by a small margin.** This check decides who may use the socket, it works, and the only reason to touch it is a test runner. With A, nobody has to work out whether the check on your Mac still does the same thing, because not a line of it changes. B is tidier, but it isn't the same check: on macOS Tokio asks for the caller's process id first, and refuses the caller when that fails, which it does for one that has already hung up. Nobody has shown that this loses anything. The plan's reviewer sent 80 valid requests to a real service and hung up before the reply: the service recorded none of them with today's code either, and all 20 of those that waited for the reply. So the case against B is only that it changes a working security check for no gain on the Mac.

- **Cost:** about 20 more lines and a second block of unsafe code, which only the tests on Linux use. The Linux check never runs the Mac's function; the Mac suite does, before this merges and before each stable release.
- **What would change my mind:** if you would rather have less unsafe code than an untouched function, B is a sound choice. So it is if Agent Office ever runs on Linux as a product, where one path for both would be worth more.
- **Unknown:** whether anything else differs between the two on macOS. The trial ran the `service` tests on the Mac with B and they passed, but none of them has a caller from another user.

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

**First run (12/30/2026, `bce214ca`): failed after about 22 minutes, on one browser test.** GitHub accepted the workflow and started it at once, and every step before the browser tests passed, with 1024 Rust tests. In the browser, 577 tests passed and `large_code_colours_without_long_tasks` failed all three tries: its longest task took 296 to 309 ms, against a limit of 250 ms. The machine was only slower. The seven fences still coloured in seven tasks, about 1,280 ms together, so the limit on GitHub's Linux machines is now 500 ms, which still fails if they run as one. It stays 250 ms on a Mac, where GitHub's machines pass it.

## Assumptions

- The product stays macOS only. Nothing here promises that the service works on Linux.
- Standard Linux runners stay free for public repos.
- `personal-dev-workflow` keeps its rule to wait for green checks. It lives outside this repo and isn't changed here.

## How to Run It on Linux

Groups 1 and 2 need Linux before `pr.yml` exists. This is the recipe, run from the repo's root; it was tried on 12/30/2026 with the trial's patch. It copies the last commit, so commit first. Never mount the checkout: a Linux build would write into the Mac's `target/`.

```sh
dir=$(mktemp -d)
git bundle create "$dir/repo.bundle" HEAD
cat > "$dir/Dockerfile" <<'EOF'
FROM ubuntu:24.04
RUN apt-get update && apt-get install -y build-essential git curl ca-certificates jq lsof procps python3 sudo unzip xz-utils libarchive-tools
RUN useradd -m -u 1001 -s /bin/bash runner && echo 'runner ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/runner
RUN v=$(curl -fsSL https://nodejs.org/dist/index.json | jq -r '[.[].version | select(startswith("v24."))][0]') && a=$(dpkg --print-architecture | sed s/amd64/x64/) && curl -fsSL https://nodejs.org/dist/$v/node-$v-linux-$a.tar.xz | tar -xJ -C /usr/local --strip-components=1
USER runner
ENV CI=true DO_NOT_TRACK=1 AO_LOAD_LIMIT_MS=500 LANG=C.UTF-8 PATH=/home/runner/.cargo/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none
COPY --chown=runner repo.bundle /home/runner/repo.bundle
RUN git clone -q /home/runner/repo.bundle /home/runner/repo
WORKDIR /home/runner/repo
RUN sudo npm install -g "$(jq -r .packageManager web/package.json)"
EOF
docker build -t ao-pr-check "$dir"
docker run -d --init --cpus 4 --name ao-pr-check ao-pr-check sleep infinity
docker exec ao-pr-check sh -c 'pnpm --dir web install --frozen-lockfile && pnpm --dir web build'

# Groups 1 and 2
docker exec ao-pr-check cargo clippy --all-targets --locked -- -D warnings
docker exec ao-pr-check cargo test --locked

# Always, at the end. Never stop Docker itself.
docker rm -f ao-pr-check && docker rmi ao-pr-check
```

A single test takes its name at the end, such as `cargo test --locked -p agent-office --lib unconnected_peer_is_refused`. From group 4 on, run every `run:` line of `pr.yml` in the container in order.

## Validation

| Task | Result |
|---|---|
| 1.2 | On Linux (arm64 container, 12/30/2026), the twin names the peer and not the service's own user: with the service side running as 1001, connections from 1001, root and `nobody` gave 1001, 0 and 65534. Checked by hand, because a test would need a second user |
| 7.1 and 7.3 | On the Mac, from a fresh clone at `cddd4bb1` with `main` merged in, every command passes: 1034 Rust tests with 3 ignored, 72 Swift tests, and 579 browser tests with none skipped and none flaky |
| 7.2 | In the Linux arm64 container, from a fresh clone at `cddd4bb1`, every `run:` line of `pr.yml` in order passes, with `CI` and the workflow's own settings: 1024 Rust tests with 13 ignored, and 578 browser tests with 1 skipped and none flaky |

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| Plan 1 (12/30/2026, `b0558bb8`) | Fresh reviewer, who also tried early hang-ups on a real service and weakened copies of `pr.yml` | 4. Q2 said option B would lose requests that are handled today; they aren't handled today either (0 of 80). The guard passed when the check never starts, or hides a failure. A stray `test.only` turns the browser suite green. The caches would almost never be used. 6 minor: Linux names a made-up user for an unconnected socket; a test that passes for the wrong reason on GitHub; nothing runs the Mac-only tests before a prerelease; the count of failed runs; Q1 contradicted itself and left out up-to-date branches; no commands for running on Linux | All applied. Q2 rewritten, and the task built on the wrong claim removed; D4 allows only known settings, with a failing case for each; `forbidOnly`, and Vitest found safe; D10 drops the caches; the rest in 1.1, 1.2, 6.1, the proposal, Q1 and the recipe |
| Plan 2 (12/30/2026, `6baa6369`) | The same reviewer, over the changes | None. 2 minor: no case removes a required setting; the proposal said no test read a real socket | Both applied: D4, 4.1 and the proposal |
| Group 1 (12/30/2026, `5f53aa37`) | Fresh reviewer | None. 2 minor: no test tells the peer's user from the service's own; no test covers the `rc == 0` check on Linux | The first is recorded under Validation. The second stays: both checks refuse, and starting from a real user's id to test one would be less safe |
| Group 2 (12/30/2026, `dff6a3b6`) | Fresh reviewer | 1, in the tests' `http_raw`: it accepted a reset after a single byte, so a reply cut off partway passed on both systems, where the Mac used to fail. 1 minor: the comment on it wasn't true | Both fixed in `71746c14`: a reset is accepted only when the reply is whole, by its `Content-Length` or its last chunk. `reply_cut_off_by_a_reset_is_an_error`, `reply_head_cut_off_by_a_reset_panics` and `whole_reply_before_a_reset_is_read` in `tests/service.rs` check it |
| Group 3 (12/30/2026, `ec82c35f`) | The reviewer of group 2 | None. 1 minor: the test no longer sees the message cut short | Left: `reconnect_message_names_only_the_session` compares the full text, and the CLI passes it straight through |
| Group 4 (12/30/2026, `1dd4b834`) | Fresh reviewer, with 78 altered copies of `pr.yml` on both systems | None. 4 minor: the guard allowed `rust-cache` and a `with` on a `run` step, and didn't require `persist-credentials: false`; a stale comment in `perf.spec.ts` | All fixed in `6262c4d6`, each with a case that the old guard let through |
| Group 5 (12/30/2026, `8b22dfad`) | Fresh reviewer | None. 1 minor: the reason in `AGENTS.md` left out the risk of the first two files | Fixed |
| Group 6 (12/30/2026, `b2e7e955`) | Fresh reviewer | 1: the list of Mac code left out the release scripts, which a release runs on a Mac. 6 minor, in wording and prerequisites | All fixed; confirmation below |
| Group 6 confirmation (12/30/2026, `cddd4bb1`) | The reviewer of group 6 | None | Covers the merge of `main` |
| Branch, T3 (12/30/2026, `73667196`) | Six fresh reviewers, each over the whole branch | None. 6 minor: the guard let a setting through straight under a step's name, which makes the file invalid; no test held `forbidOnly`; the list of Mac code left out `ThreadCard.vue`; three wordings, one of them in the pull request's text | All fixed, the first two each with a test that failed before |
| First run's fix and the merge of `main` (12/30/2026, `58795d05`) | Fresh reviewer | None. 2 minor: the looser limit also covered GitHub's Macs, which don't need it; the list of Mac code left out `CommentSurface.vue` | Both fixed |
