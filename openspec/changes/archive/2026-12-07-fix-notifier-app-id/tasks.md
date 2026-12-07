# Tasks: Give the Notifier a New App Id

## 1. New App Id (Tier T1)

- [x] 1.1 `crates/agent-office/tests/notifier_bundle.rs`: `notifier_bundle_id_is_notify`; `crates/agent-office/src/signing.rs`: `signing_requirements_pin_committed_certificate` expects `local.agent-office.notify`. Test: both fail before 1.2.
- [x] 1.2 `macos/notifier/Info.plist` and `macos/signing/notifier.req`: the new id (D1, D2). Test: both tests pass; `macos/notifier/build.sh` signs the bundle with `Identifier=local.agent-office.notify`.
- [x] 1.3 `macos/notifier/build.sh`, `stamp-version.sh` comments and the `service-lifecycle` delta drop the claim that a higher version refreshes the icon (D3). `README.md` (Notifications): a note that a build with the new id needs switching on again, and the old entry can be switched off. `docs/roadmap.md`: a row. Records: the archived `fix-notifier-icon-version` (live check result, task 2.1) and `add-release-builds` (group 7). Test: `openspec validate --all --strict` passes.
- [x] 1.4 Acceptance: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `sh scripts/release/test.sh`, `openspec validate --all --strict` pass.

## 2. After the Merge

- [x] 2.1 **(owner's yes)** Install the merge's prerelease; read back the installed notifier's id and its LaunchServices record (no record left for the old id at that path). The owner allows the new Agent Office entry, and confirms the next notification shows the desk icon. Done 12/7/2026: see Live Check in `design.md`.
