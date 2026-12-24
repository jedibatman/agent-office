Review tier: T2 (the release workflow's gates; what gets published to every installed copy).

## 1. The Tag's Version

- [x] 1.1 `.github/workflows/release.yml`: on a tag run, a step after the checkout and before GitVersion runs `git checkout -B main`. Test: `workflow_tag_run_versions_the_tagged_commit` in `scripts/release/test.sh`
- [x] 1.2 `scripts/release/guard.sh`: a tag run fails when a prerelease that sorts below its version comes from a commit it doesn't contain (D6). Test: `guard_refuses_a_stable_tag_behind_its_prerelease` in `scripts/release/test.sh`

## 2. Tests Before a Stable Release

- [x] 2.1 New `.github/workflows/test.yml` (D2). Test: `workflow_tests_hold_no_secret` and `workflow_tests_run_every_suite` in `scripts/release/test.sh`
- [x] 2.2 `.github/workflows/release.yml`: the `test` job, and the conditions of `release` and `feed`. Test: `workflow_tests_gate_only_a_tag` in `scripts/release/test.sh`

## 3. Written Notes

- [x] 3.1 `scripts/release/publish.sh`: a tag run passes `--notes-file docs/releases/<version>.md` when the file has text, else `--generate-notes`. Test: `workflow_stable_release_uses_written_notes` in `scripts/release/test.sh`; `workflow_tag_publishes_stable` still passes
- [x] 3.2 New `docs/releases/0.1.0.md`. Test: `sh scripts/docs/check-links.sh`

## 4. Docs

- [x] 4.1 `docs/operations.md` (Releasing: the steps for a stable release, its notes, a failed test), `docs/architecture/flows.md` (Release Pipeline), `docs/architecture/README.md` (Known Gaps), `docs/architecture/bindings/platform/macos.md`, `docs/development.md` (Tests), `AGENTS.md` (Docs Map), `docs/roadmap.md`. Test: `sh scripts/docs/check-links.sh`

## 5. Acceptance

- [ ] 5.1 Run and record in `design.md`: `sh scripts/release/test.sh`; both workflow files parse as YAML; every command in `test.yml` passes from a fresh checkout; `sh scripts/docs/check-links.sh`; `openspec validate fix-stable-release-flow --strict`

After the merge (tracked in the roadmap, not here): see the merge's own prerelease and feed go out; rehearse a tag run on that prerelease's tag (`docs/operations.md`, Releasing) and get its tests green; then, with the owner's yes, fetch and tag the tested commit `v0.1.0` by its SHA.
