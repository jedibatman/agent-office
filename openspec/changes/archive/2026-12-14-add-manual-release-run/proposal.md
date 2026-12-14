## Why

The first release run in the new public repo (12/14/2026) failed before it started: the repo's Actions allow-list blocked every outside action. A run that fails at startup can't be retried, and the release workflow only ran on a push to `main` or a tag, so the only way to try again was another code change. A release should be startable by hand.

## What Changes

- `release.yml` also runs when started by hand (`workflow_dispatch`, `gh workflow run release.yml`), and behaves as a push to the branch it was started on.
- `guard.sh` publishes nothing from a branch other than `main`, so a run started by hand on another branch fails without publishing. A push could already only come from `main`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `release-delivery`: Release Workflow gains a run started by hand.

## Impact

- `.github/workflows/release.yml`, `scripts/release/guard.sh`, `scripts/release/test.sh` (a new test, `workflow_runs_by_hand_only_from_main`).
- Docs: `docs/operations.md` (Releasing), `docs/architecture/flows.md` (Release Pipeline), the roadmap.
- No service, CLI, plugin or schema change.
