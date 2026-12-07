# Tasks: Fix the Notifier Icon Version

## 1. Stamp a Growing Bundle Version (Tier T1)

- [x] 1.1 `crates/agent-office/tests/notifier_bundle.rs`: `stamped_notifier_bundle_version_is_the_commit_count` and `unstamped_notifier_bundle_version_is_the_commit_count` run the stamp script on a copy of `macos/notifier/Info.plist`; `notifier_stamp_outside_the_repo_fails_only_when_stamped` (added in review) runs a copy of the script outside any clone. Test: the first two fail before 1.2 (the script doesn't exist yet).
- [x] 1.2 `macos/notifier/stamp-version.sh` (new) sets `CFBundleVersion` to the commit count, and with `AGENT_OFFICE_VERSION` the short version and `AgentOfficeVersion`; fails for a stamped build that can't count (D1, D2). `macos/notifier/build.sh` calls it in place of its own stamping. Test: the tests from 1.1 pass; `macos/notifier/build.sh` with and without `AGENT_OFFICE_VERSION` builds a bundle that passes `codesign --verify --strict`.
- [x] 1.3 `docs/roadmap.md`: a row for this change. Test: `openspec validate fix-notifier-icon-version --strict` passes.
- [x] 1.4 Acceptance: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `sh scripts/release/test.sh`, `openspec validate --all --strict` pass.

## 2. After the Merge

- [x] 2.1 **(owner's yes)** Install the merge's prerelease; read back the installed notifier's `CFBundleVersion` (the commit count) and the LaunchServices record. The owner confirms the next notification shows the desk icon; if it is still blank, follow D3's fallbacks (each with the owner's yes) and record it in `design.md`. Done 12/7/2026: `CFBundleVersion` 509 read back; the icon stayed blank after both fallbacks that were possible (see Live Check in `design.md`).
