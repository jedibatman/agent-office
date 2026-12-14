Review tier: T1 (release workflow trigger; one guard line).

## 1. Manual Run

- [x] 1.1 `release.yml`: `workflow_dispatch:` beside `push:`. `guard.sh`: a branch run on a branch other than `main` exits 1 before any `gh` call, and a tag run for a prerelease version exits 1. Test: `workflow_runs_by_hand_only_from_main` in `scripts/release/test.sh` fails before the change and passes after; `sh scripts/release/test.sh` all passed.
- [x] 1.2 Docs: `docs/operations.md` Releasing says how to start a release by hand; `docs/architecture/flows.md` Release Pipeline names the trigger. Test: `sh scripts/docs/check-links.sh` exits 0; `openspec validate --all --strict` passes.
