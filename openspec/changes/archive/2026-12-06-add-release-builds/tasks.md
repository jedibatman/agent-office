# Tasks: Add Release Builds

Work each code group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never GPG- or SSH-signed). See `design.md` for constants and decisions. Groups run in order; each ends with its own tests passing. Steps marked **(owner's yes)** change the machine or write outside the repo: ask first, then read back.

Branch review tier: T3 (signing secrets and a workflow that publishes releases). Six reviewers.

## 0. Baseline, Versions and the Certificate

Review tier: T1 (checks and outside setup; no product code).

- [x] 0.1 Fetch and confirm `feat/add-release-builds` is on current `origin/main`; if `main` moved, merge it with one merge commit. Check no open PR or active change touches `crates/agent-office/build.rs`, `cli/mod.rs`, `cli/service.rs`, `launchd.rs`, `service/agent_api.rs`, `macos/notifier/build.sh` or `.github/`
- [x] 0.2 Run the Acceptance Commands; record failures that also fail on `origin/main` as pre-existing under a Baseline heading in `design.md`
- [x] 0.3 **(owner's yes)** Run the `gittools/gitversion` Docker image against scratch clones with the D2 `GitVersion.yml`: no tag (expect `0.1.0-pre.N`), a `v0.1.0` tag on HEAD (expect `0.1.0`), one commit after it (expect `0.1.1-pre.N`); a workflow-style `v0.1.1-pre.2` tag on HEAD then one more commit (expect a version above `0.1.1-pre.2`, never one already used). Record the outputs in `design.md`; adjust `GitVersion.yml` (mode name included) until they match D2. Remove the image afterwards
- [x] 0.4 **(owner's yes)** Make the certificate per D4 in the scratchpad. Prove it signs: save the user keychain search list (`security list-keychains -d user`), then through a fresh temporary keychain with exactly D3's CI steps, sign a scratch copy of a dev binary with `--identifier local.agent-office --timestamp=none` and pass `codesign --verify --strict -R=` with the requirement worked out from the certificate's SHA-1; delete that keychain, restore the saved search list and read it back. Then set `MACOS_CODESIGN_P12_BASE64` and `MACOS_CODESIGN_P12_PASSWORD` with `gh secret set`, read back `gh secret list`, commit the DER certificate as `macos/signing/agent-office-codesign.cer`, then delete the scratch key files
- [x] 0.5 Commit "Add GitVersion config and the code-signing certificate"

## 1. Version

Review tier: T1.

- [x] 1.1 Write the failing tests: in `crates/agent-office/tests/version.rs`, `version_flag_prints_version` (`--version` prints `agent-office ` + `VERSION`), `dev_build_version_sorts_below_releases` (unstamped `VERSION` starts with `0.0.0-dev` and is below `0.1.0-pre.1` by `semver`); in `crates/agent-office/tests/service.rs`, `status_reports_running_version`. Run `cargo test` and expect FAIL
- [x] 1.2 Implement D2 stamping in `crates/agent-office/build.rs` (`semver` build dependency; `AO_VERSION`; `rerun-if-env-changed`), `crates/agent-office/src/version.rs`, clap `version` in `main.rs` (where the `Parser` lives), `version` in `/ping` (`service/agent_api.rs`) and in `service status` (`cli/service.rs`). Add `build_uses_stamped_version` and `build_refuses_invalid_version` as tests that run `cargo build` with the variable set in a scratch target folder (a cold nested build took about 10 s, so they run with the normal suite and are not ignored). Verify `cargo test` passes
- [x] 1.3 Commit "Stamp a semver version into the binary"

## 2. Service Check

Review tier: T1.

- [x] 2.1 Write the failing tests in `crates/agent-office/tests/service.rs`: `service_check_migrates_empty_home`, `service_check_refuses_locked_home` (hold the lock with the test helper; the database file's bytes are unchanged), `service_check_refuses_newer_schema` (set `user_version` above the newest). Run `cargo test` and expect FAIL
- [x] 2.2 Implement `ServiceCommand::Check { home }` in `cli/service.rs` per D7, reusing `ao_core`'s open-and-migrate and `service::lock`. Verify `cargo test` passes
- [x] 2.3 Commit "Add service check"

## 3. Plugin From the Binary

Review tier: T2 (writes outside the repo's own files, runs another program).

- [x] 3.1 Write the failing tests: in `crates/agent-office/src/plugin_install.rs` unit tests, `install_writes_plugin_at_binary_version` (temp home; every embedded file present; `plugin.json` version equals `VERSION`; marketplace JSON as D6), `plugin_write_replaces_earlier_copy_whole` (a stale extra file from an earlier copy is gone; no `claude-plugin.tmp-*` left); in `crates/agent-office/tests/launchd.rs`, through the fake `Launchctl`, `install_warns_when_plugin_refresh_fails` (a fake `claude` on `PATH` that exits 1, and no `claude` at all: install succeeds with a warning naming the step), `install_from_release_layout` (binary in `<tmp>/bin/` with `<tmp>/notifier/AgentOfficeNotifier.app`: notifier and plugin installed). The existing `hook_unknown_event_exits_0` in `tests/hooks.rs` already covers unknown hook events; leave it. Run `cargo test` and expect FAIL
- [x] 3.2 Implement `crates/agent-office/src/plugin_install.rs` per D6 (`write` with `renamex_np` `RENAME_SWAP` through `libc`, public `refresh`), add `rerun-if-changed=../../plugin` to `build.rs`, make `launchd::install_notifier` public, and call `write` from `launchd::install` after the notifier step and `refresh` once the service has bootstrapped, warnings into the report. The refresh runs `claude` through a small trait so tests use a fake. Verify `cargo test` passes
- [x] 3.3 Commit "Install the plugin from the binary"

## 4. Signing Parts

Review tier: T1.

- [x] 4.1 Write the failing test `signing_requirements_pin_committed_certificate` in `crates/agent-office/src/signing.rs`: both requirement strings name their identifier and the SHA-1 of `macos/signing/agent-office-codesign.cer` (computed in the test with `sha1` as a dev dependency). Run `cargo test` and expect FAIL
- [x] 4.2 Add `macos/signing/agent-office.req` and `notifier.req` per D4, `crates/agent-office/src/signing.rs` with `AGENT_OFFICE_REQ` and `NOTIFIER_REQ`; teach `macos/notifier/build.sh` `CODESIGN_IDENTITY`, `CODESIGN_KEYCHAIN`, `--timestamp=none` and the version in `Info.plist` (D5). Check `macos/notifier/build.sh` still builds and signs ad hoc with no variables set (`codesign -dv` shows `Signature=adhoc`). Verify `cargo test` passes
- [x] 4.3 Commit "Pin the signing identity and let the notifier build sign with it"

## 5. Release Workflow

Review tier: T3 (secrets and publishing).

- [x] 5.1 Write the failing tests in `scripts/release/test.sh` (plain POSIX shell, a fake `gh` on `PATH` that records its arguments and serves fixture JSON): `workflow_fails_on_tag_version_mismatch`, `workflow_skips_rerun_of_existing_release` (tag on the same commit, for a main run and for a tag run: success, no create), `workflow_fails_on_repeated_version` (existing release on another commit: failure), `workflow_main_push_of_stable_version_defers_to_tag` (version without `-pre.` on a main push: success, no create), `workflow_keeps_newest_twenty_prereleases` (21 prereleases and 2 stable: one delete with `--cleanup-tag`, no stable touched), `workflow_main_push_publishes_prerelease` and `workflow_tag_publishes_stable` (the `gh release create` arguments). Run `sh scripts/release/test.sh` and expect FAIL
- [x] 5.2 Implement `scripts/release/guard.sh` (version checks and the exists check), `scripts/release/publish.sh` (create) and `scripts/release/prune.sh`, and `.github/workflows/release.yml` per D3 calling them (pack with `COPYFILE_DISABLE=1`), with `workflow_skips_docs_only_push` covered by a test that checks the workflow's `paths` list in order: `docs/x.md`, `openspec/y.md` and `README.md` build nothing; `plugin/skills/agent-office/SKILL.md` and `crates/agent-office/src/lib.rs` build. Third-party actions pinned by commit SHA. Verify `sh scripts/release/test.sh` passes
- [x] 5.3 Commit "Add the release workflow"

## 6. Docs

Review tier: T0.

- [x] 6.1 `README.md`: Install From a Release (D5), the version commands, Moving the Plugin Marketplace (D6, the one-time switch), Releases (merges are prereleases, tag `vX.Y.Z` for stable). `docs/roadmap.md`: M6 row and section. `docs/specs/2026-12-03-agent-office-design.md`: self-update is no longer a non-goal (owner, 12/6/2026, M6)
- [x] 6.2 Commit "Document releases and installing from one"

## 7. After the Merge: First Releases and the Cut-Over

Review tier: — (machine steps; each step's read-back is its check, shown on a checks page).

- [x] 7.1 Read back the first workflow run and its prerelease: assets, checksum, `prerelease: true`, and that its smoke step `release_satisfies_committed_requirements` (`codesign --verify --strict -R=` on both) passed; download the tarball and run the same `codesign` checks locally Done 12/6/2026: run 47667911272 passed; `v0.1.0-pre.368` prerelease with tarball and checksum; checksum and both `codesign` checks pass locally.
- [x] 7.2 **(owner's yes, at a moment no open session's page is waiting)** Back up the database as a record (`sqlite3 .backup`), download and verify the prerelease, check `xattr` shows no quarantine, run its `service install`; read back `service status` (version) and the plugin folder Done 12/6/2026: database backed up (`agent-office.sqlite.m6-backup`, integrity ok); no quarantine; `service install` of pre.368; `service status` reported `0.1.0-pre.368`; the plugin folder held `0.1.0-pre.368`.
- [x] 7.3 **(owner's yes)** Move the user-scope `agent-office` marketplace from the checkout to `<home>/claude-plugin` per the README; read back `claude plugin list` and the installed plugin's version. Owner runs `/reload-plugins` in open sessions Done 12/6/2026: marketplace re-added from the service home; `claude plugin list` showed `agent-office@agent-office` `0.1.0-pre.368` read from there.
- [x] 7.4 **(owner's yes)** When the next prerelease exists, install it the same way; confirm with the owner that a notification still posts without switching the notifier on again (the D4 check). If it doesn't, record it and raise the Developer ID question Done 12/7/2026: later prereleases (pre.483 to pre.509) were installed the same way and notifications kept posting without switching the helper on again; their blank icon is a separate fault, fixed in `fix-notifier-app-id`.

## Acceptance Commands

From the repo root:

```sh
pnpm --dir web install --frozen-lockfile && pnpm --dir web build
cargo build && cargo test
cargo clippy --all-targets -- -D warnings && cargo fmt --check
pnpm --dir web typecheck && pnpm --dir web test
sh scripts/release/test.sh
macos/notifier/build.sh
openspec validate --all --strict
```
