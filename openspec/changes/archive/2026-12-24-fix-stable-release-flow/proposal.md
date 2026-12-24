## Why

No stable release has been made yet, and the owner wants `0.1.0` soon. A simulated tag run (12/24/2026) showed the flow would fail as soon as `main` moves past the tagged commit: GitVersion sees a commit on no branch, answers `0.1.1--no-branch-.1` instead of `0.1.0`, and the guard refuses it. Release builds wait up to ten minutes for a runner, so one merge in that time is enough. The tag would then stand without a release. Two more gaps matter for a stable release: no test runs before it is published, and its notes are only GitHub's list of pull requests.

## What Changes

- A tag run puts the tagged commit on a local `main` before GitVersion runs, so the version is right wherever `main` has got to. The guard's existing checks stay.
- A new workflow, `test.yml`, runs the full test suites. A tag run calls it and publishes only when it passes. It can also be started by hand, so `main` can be tested on GitHub before it is tagged.
- A stable release uses the notes in `docs/releases/<version>.md` from the tagged commit, and GitHub's generated list when that file is missing or blank.
- The guard refuses a stable tag on a commit older than a prerelease that sorts below it, which would put older code on the Macs that run that prerelease.
- The notes for `0.1.0` are written.
- Merges to `main` publish prereleases as before, without the tests.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `release-delivery`: a tag's version no longer depends on where `main` is; a stable release is tested first, and never replaces newer code; a stable release uses written notes.

## Impact

- `.github/workflows/release.yml`, new `.github/workflows/test.yml`, `scripts/release/guard.sh`, `scripts/release/publish.sh`, `scripts/release/test.sh`, new `docs/releases/0.1.0.md`.
- Docs: `docs/operations.md` (Releasing), `docs/architecture/flows.md` (Release Pipeline), `docs/architecture/README.md` (Known Gaps), `docs/architecture/bindings/platform/macos.md`, `docs/development.md` (Tests), `AGENTS.md` (Docs Map), the roadmap.
- No service, CLI, plugin, UI or schema change. No secret reaches the new workflow.
