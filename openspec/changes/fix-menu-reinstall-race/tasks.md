# Tasks: Count a Menu the Service Loaded During a Reinstall

## 1. Install Counts a Menu Loaded Meanwhile

Review tier: T1 (one call in the installer, covered by a fake `Launchctl`).

- [x] 1.1 `crates/agent-office/src/launchd.rs`: `install_menu` calls `bootstrap_retrying(…, Some(MENU_LABEL))`. Test in `crates/agent-office/tests/launchd.rs`: `install_counts_a_menu_the_service_loaded_meanwhile` (failed before the fix).

## Acceptance

- [x] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` pass.
- [x] `openspec validate fix-menu-reinstall-race --strict` passes.
- [ ] Archive on the branch: `openspec archive fix-menu-reinstall-race --yes`, then `openspec validate --all --strict` passes.
