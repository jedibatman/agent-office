## Why

Nothing tests a pull request on GitHub before it merges. The last 43 merged with no check, and a merge that breaks a test still publishes a prerelease. The full suite in `test.yml` needs a Mac, and GitHub often has none free: of the last 12 failed runs of the Release and Test workflows (12/23 to 12/29/2026, read on 12/30, leaving out cancelled runs and Dependabot's), 9 ended with "The job was not acquired by Runner".

A trial on 12/30/2026 showed that almost all of the suite can run on Linux, where runners are plentiful and, for a public repo, free. Two smaller gaps came up beside it: a test that can't fail, and review tiers that rate changes to the most sensitive code too low.

## What Changes

- A new workflow, `pr.yml`, runs on every pull request, on Linux: every suite in the Tests table but the Mac app's Swift tests and the notices check. `scripts/release/test.sh` fails when it misses one, or when the workflow is changed so that it might not run or might hide a failure. A `test.only` left in a browser test fails the run on GitHub.
- The Rust code compiles and its tests pass on Linux. Ten tests that need a macOS tool are ignored there, and one browser test that depends on the Mac's font is skipped. What the Mac app does stays the same.
- The socket's same-user check gets tests for a peer whose user can't be read.
- `quiet_sessions_prints_one_line_each` checks the reconnect message's own words, so an empty message fails it.
- `AGENTS.md` gains a Sensitive Paths section, which makes a change to those files a T3 review.

Not in this change: running Agent Office on Linux as a product, tests on a Mac for each pull request, and any change to what a merge or a tag publishes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `release-delivery`: pull requests run the suites on Linux.
- `agent-socket-api`: a peer whose user id can't be read is refused. The service already does this; the spec didn't say so, and no test covered a real socket whose user can't be read.

## Impact

- Workflows and scripts: new `.github/workflows/pr.yml`; `scripts/release/test.sh`.
- Rust: `service/auth.rs`, `service/lock.rs`, `launchd.rs` and `update/install.rs` under `crates/agent-office/src/`.
- Tests: `common/mod.rs`, `cli.rs`, `launchd.rs`, `liveness.rs`, `notifier_bundle.rs` and `service.rs` under `crates/agent-office/tests/`; `comments.spec.ts`, `perf.spec.ts` (a comment) and the new `fonts.conf` under `web/e2e/`; `web/playwright.config.ts`.
- Docs: `AGENTS.md`, `docs/development.md`, `docs/operations.md`, `docs/architecture/README.md`, `docs/architecture/flows.md`, `docs/architecture/bindings/platform/macos.md`, `docs/roadmap.md`, `docs/decisions/README.md`.
- No change to the store, the schema, the CLI, the plugin or the browser UI.
- The owner answered four choices on 12/30/2026: see Owner's Decisions in `design.md`.
