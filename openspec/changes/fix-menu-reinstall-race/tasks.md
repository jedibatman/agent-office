# Tasks: Count a Menu the Service Loaded During a Reinstall

## 1. Install Counts a Menu Loaded Meanwhile

Review tier: T1 (one call in the installer, covered by a fake `Launchctl`).

- [x] 1.1 `crates/agent-office/src/launchd.rs`: `wait_until_label_unloaded` says whether the job went; `install_menu` passes `Some(MENU_LABEL)` to `bootstrap_retrying` only then. Tests in `crates/agent-office/tests/launchd.rs`: `install_counts_a_menu_the_service_loaded_meanwhile` (failed before the fix) and `install_warns_when_the_old_menu_never_went`.

## Acceptance

- [x] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` pass.
- [x] `openspec validate fix-menu-reinstall-race --strict` passes.
- [ ] Archive on the branch: `openspec archive fix-menu-reinstall-race --yes`, then `openspec validate --all --strict` passes.
