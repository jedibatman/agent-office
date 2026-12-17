# Proposal: Count a Menu the Service Loaded During a Reinstall

## Why

In the menu bar app's hands-on check (12/17/2026, release 0.1.0-pre.834), running `agent-office service install` a second time warned "the menu bar app could not be started (launchctl bootstrap failed (exit status: 5) …)". The menu was running anyway. The install restarts the service, and the new service loads the menu job at start-up (`load_menu`) while the install is loading it too, so launchd refuses the install's bootstrap as already loaded. The service's own path already counts a job another caller loaded as done; the install's path didn't.

**Goal:** a reinstall warns about the menu only when the menu job really isn't loaded.

## What Changes

- **Install.** `install_menu` in `crates/agent-office/src/launchd.rs` bootstraps the menu job the way `load_menu` does: once the old menu job has gone, a failed bootstrap whose menu job is loaded after all counts as done. If the old job never went, a refused bootstrap is still retried and warned about.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `service-lifecycle`: "Menu LaunchAgent Install and Uninstall" gains a scenario for a menu loaded meanwhile.

## Impact

`crates/agent-office/src/launchd.rs` and its tests. No change to files, commands or the schema.
