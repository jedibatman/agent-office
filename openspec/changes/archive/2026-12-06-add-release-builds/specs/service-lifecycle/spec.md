## MODIFIED Requirements

### Requirement: Lock-Based Status
`service status` SHALL print `{"state", "pid"}`, plus `"version"` when `/ping` answered. The service is alive if a write-lock probe (`fcntl(F_GETLK)`) over the whole of `service.lock` reports a conflict; the probe takes no lock. If alive, `/ping` gets 10 s: an answer is "running", a timeout "running (slow)"; never "not running" while the lock is held. The pid is for display only.

#### Scenario: No lock holder (`status_without_lock_holder_is_not_running`)
- **WHEN** no process holds the lock, even with a stale `service.json` whose pid has been reused
- **THEN** status is "not running"

#### Scenario: Lock and ping ok (`status_with_lock_and_ping_ok_is_running`)
- **WHEN** the lock is held and `/ping` answers
- **THEN** status is "running"

#### Scenario: Lock and slow ping (`status_with_lock_and_slow_ping_is_running_slow`)
- **WHEN** the lock is held and `/ping` does not answer within its timeout
- **THEN** status is "running (slow)"

### Requirement: Launchd Uninstall
`agent-office service uninstall` SHALL boot out the service and remove the plist, the `~/.local/bin/agent-office` symlink only if it points to `<home>/bin/agent-office`, and from `<home>/bin` only `agent-office` and install's temp files, then `<home>/bin` itself if that leaves it empty, and any work folders a cut-short plugin write left (`claude-plugin.tmp-<pid>`); `<home>/claude-plugin/` itself is kept. It SHALL never delete the database or anything else that isn't its own.

#### Scenario: Uninstall keeps your data (manual check, task 7.6)
- **WHEN** `service uninstall` runs after an install with published pages
- **THEN** the plist, our symlink and `<home>/bin` are gone, and the database is still in the home

#### Scenario: Someone else's symlink (code-review check; `uninstall_leaves_a_link_that_points_elsewhere`)
- **WHEN** `~/.local/bin/agent-office` points somewhere other than `<home>/bin/agent-office`
- **THEN** uninstall leaves it in place

### Requirement: Notifier Bundle Install
`service install` SHALL copy `AgentOfficeNotifier.app` from `<exe dir>/../notifier/`, when present, to a temp name in `<home>` and rename it into place; with none present, or when the copy fails, it SHALL warn once and go on. `service uninstall` SHALL remove `<home>/AgentOfficeNotifier.app` and its leftover `.AgentOfficeNotifier.app.<pid>.tmp` and `.old` copies, and nothing else of the home besides the plugin work folders (Launchd Uninstall).

#### Scenario: Notifier placed (`install_places_notifier_bundle_by_rename`)
- **WHEN** install's file step runs against test targets with a notifier bundle beside the binary, and again with none
- **THEN** the first leaves `<home>/AgentOfficeNotifier.app` with the bundle's files, and the second warns once and leaves the earlier bundle alone

#### Scenario: Copy fails (`install_goes_on_when_notifier_copy_fails`)
- **WHEN** install's file step runs with a notifier bundle beside the binary that can't be read
- **THEN** it warns once, installs the binary and bootstraps the service, and leaves the earlier bundle and no temp copy

#### Scenario: Notifier removed (`uninstall_removes_notifier_bundle_only`)
- **WHEN** uninstall's file step runs against test targets holding the notifier bundle and the database
- **THEN** the bundle is gone and the database is still there
