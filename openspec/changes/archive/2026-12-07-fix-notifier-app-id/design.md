# Design: Give the Notifier a New App Id

## Findings (12/7/2026)

- On `v0.1.0-pre.509` (notifier bundle version 509) notifications still showed a blank icon; restarting `usernoted` and `NotificationCenter` changed nothing.
- `NSWorkspace` draws the desk icon for the installed bundle, and LaunchServices lists it with `AppIcon.icns`.
- A copy of the installed bundle with the id `local.agent-office.icontest`, signed ad hoc, in a folder beside the service home, registered with `lsregister -f` and started by running its executable directly (as the service does) showed the desk icon in System Settings › Notifications and in its notification (the owner checked both). The copy was then unregistered and deleted.
- System Settings › Notifications offers no way to remove an app, only to switch it off.

## Decisions

- **D1: a new id, `local.agent-office.notify`.** It is the only way left to get a fresh entry. The name stays Agent Office, so the owner sees one more Agent Office in the list; the old one can be switched off.
- **D2: same bundle name and path.** `AgentOfficeNotifier.app` and its executable keep their names, so install, uninstall and the service's notifier path don't change. `lsregister -f` on the replaced bundle updates the record at that path to the new id (checked by the live check's LaunchServices read-back).
- **D3: keep the growing bundle version** from `fix-notifier-icon-version`. It didn't fix this, but it costs nothing and keeps the version honest; its requirement and the build comments stop claiming it refreshes the icon.

## Review Record

| Round | Reviewer | Material findings | Changes |
|---|---|---|---|
| 1 | Independent reviewer (T1, single layered pass) at 4c02704 | 1: the spec and build comments still said a higher version refreshes the icon | MODIFIED Notifier Bundle Version and reworded comments; minor: README tells you to clear old notifications, scenario names both tests, 7.4 note says "through pre.509", PR text lists the roadmap edits and links the folder in full. Closed: no further material findings |
