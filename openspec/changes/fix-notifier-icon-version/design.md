# Design: Fix the Notifier Icon Version

## Findings (12/7/2026)

- LaunchServices holds one record for `local.agent-office.notifier`, at the installed bundle, with `icons: Contents/Resources/AppIcon.icns`, registered at the last install.
- The installed `AppIcon.icns` matches the committed one, and its images render the desk icon.
- The installed bundle's `CFBundleVersion` and `CFBundleShortVersionString` are both `0.1.0`, as for every release; the source `Info.plist` has `1`, which is what the bundle carried when it first posted (12/4/2026, before the icon was added on 12/5/2026).

## Decisions

- **D1: build number from the commit count.** `git rev-list --count HEAD` grows with every commit on `main`, is the same for a source and a release build of one commit, and is far above `1` (498 at `e32e4d4`). A GitVersion number was rejected: its prerelease number resets after a stable tag.
- **D2: fail release builds that can't count.** A shallow or git-less checkout gives a wrong or missing count. A build with `AGENT_OFFICE_VERSION` set fails rather than ship a falling version; a source build warns and keeps the plist's `1`.
- **D3: no other cache reset.** Install doesn't restart or reset Notification Center's processes: the bundle version is the documented signal. If the live check still shows a blank icon, the fallback is for the owner to remove Agent Office from System Settings › Notifications and let the next notification add it back; that would be recorded here and raised as a new change.

## Review Record

| Round | Reviewer | Material findings | Changes |
|---|---|---|---|
