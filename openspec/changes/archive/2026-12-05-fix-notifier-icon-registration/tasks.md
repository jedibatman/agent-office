# Tasks: Register the Notifier Helper With macOS

## 1. Register and Unregister the Helper

Review tier: T1 (installer change on a local system call, behind the existing fakeable trait).

- [x] 1.1 `crates/agent-office/src/launchd.rs`: the `Launchctl` trait gains `register_app` and `unregister_app`; `SystemLaunchctl` runs `/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister` with `-f` or `-u` and the bundle path as separate arguments, never through a shell. `install` calls `register_app` on `<home>/AgentOfficeNotifier.app` after a new copy is in place; a failure is one warning and install goes on. `uninstall` calls `unregister_app` before removing a real helper folder, ignoring errors. Tests in `crates/agent-office/tests/launchd.rs`: `install_registers_the_new_notifier_with_launchservices`, `install_warns_and_goes_on_when_registration_fails`, `install_without_a_notifier_registers_nothing`, `uninstall_unregisters_the_notifier_before_removing_it`.
- [x] 1.2 `README.md`: the `service install` paragraph says install registers the helper with macOS so notifications show its icon.

## Acceptance

- [x] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` pass.
- [x] `openspec validate fix-notifier-icon-registration --strict` passes.

After merge (owner's yes needed, it changes the machine): rebuild, `service install`, then the LaunchServices dump lists only the installed helper, with `AppIcon.icns`, registered at the install time.
