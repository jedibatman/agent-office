# Design: Fix the Notifier Icon Version

## Findings (12/7/2026)

- LaunchServices holds one record for `local.agent-office.notifier`, at the installed bundle, with `icons: Contents/Resources/AppIcon.icns`, registered at the last install.
- The installed `AppIcon.icns` matches the committed one, and its images render the desk icon.
- The installed bundle's `CFBundleVersion` and `CFBundleShortVersionString` are both `0.1.0`, as for every release; the source `Info.plist` has `1`, which is what the bundle carried when it first posted (12/4/2026, before the icon was added on 12/5/2026).

## Decisions

- **D1: build number from the commit count.** `git rev-list --count HEAD` grows with every commit on `main`, is the same for a source and a release build of one commit, and is far above `1` (498 at `e32e4d4`). A GitVersion number was rejected: its prerelease number resets after a stable tag. The count only counts in this repo's own full clone, so a source folder unpacked inside another repo can't borrow that repo's count. Two installs can still lower it: a source build from a branch ahead of `main` followed by an older prerelease, and moving from a prerelease to a stable tag cut on an older commit. Either only matters if the icon changes again, and the next higher build fixes it.
- **D2: fail release builds that can't count.** A shallow or git-less checkout gives a wrong or missing count. A build with `AGENT_OFFICE_VERSION` set fails rather than ship a falling version; a source build warns and keeps the plist's `1`.
- **D3: no other cache reset.** Install doesn't restart or reset Notification Center's processes: the bundle version is the signal. If the live check still shows a blank icon, the fallbacks, each with the owner's yes, are: first, restart the notification daemon (`killall usernoted`; it comes back on its own); then, if that fails, remove Agent Office from System Settings › Notifications where the pane offers it, which also drops its permission, so the next notification asks again. Either would be recorded here and raised as a new change.

## Review Record

| Round | Reviewer | Material findings | Changes |
|---|---|---|---|
| 1 | Independent reviewer (T1, single layered pass) at 523b6e5 | None; 5 minor | Count only in this repo's own clone; test for a stamped build outside the repo and the unstamped count above 1; D1 notes when the count can fall; D3 fallback starts with restarting `usernoted`; PR text says 498 at `e32e4d4`. Closed: no further material findings |

## Live Check (12/7/2026)

On `v0.1.0-pre.509` the installed notifier had `CFBundleVersion` 509 and LaunchServices listed it at version 509 with its icon, but notifications still showed a blank icon. D3's first fallback, restarting `usernoted` and `NotificationCenter` (owner's yes), changed nothing, and its second is not possible: System Settings › Notifications can switch an app off but not remove it. A copy of the notifier under another app id showed the icon, so the diagnosis above was incomplete: the blank icon belongs to Notification Center's entry for the old app id, and a higher version doesn't refresh it. Followed up by `fix-notifier-app-id`.
