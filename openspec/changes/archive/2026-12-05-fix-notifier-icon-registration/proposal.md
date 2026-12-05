# Proposal: Register the Notifier Helper With macOS

## Why

After the visual identity change (12/5/2026) the notifier helper carries the app icon, but notifications still showed the generic icon. `service install` replaces `AgentOfficeNotifier.app` in place under the same bundle id, and macOS LaunchServices kept its record from before the bundle had an icon. Notification Center draws the icon from that record. An old record from a deleted build folder, also without an icon, was registered under the same id. Refreshing the record by hand fixed it on the owner's Mac on 12/5/2026; a later reinstall can leave it stale again.

## What Changes

- `service install` asks LaunchServices to register the installed helper again (`lsregister -f`) each time it places a new copy. A failed registration is a warning, and install goes on.
- `service uninstall` asks LaunchServices to forget the helper (`lsregister -u`) before removing it, so no stale record is left behind.
- Both calls go through the installer's existing system-call trait, so tests record them and never touch the real LaunchServices database.

## Capabilities

### Modified Capabilities

- `service-lifecycle`: the notifier helper is registered with LaunchServices on install and unregistered on uninstall.

## Impact

- `crates/agent-office/src/launchd.rs` (trait, install, uninstall), `crates/agent-office/tests/launchd.rs` (fake and tests), `README.md` (one line).
- No schema, API or UI change. Takes effect for the owner at the next `service install`.
