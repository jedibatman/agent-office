# Proposal: Give the Notifier a New App Id

## Why

Mac notifications from agent-office show a blank icon. `fix-notifier-icon-version` (PR 25) raised the notifier's bundle version, and restarting Notification Center's processes didn't help either. On 12/7/2026 a copy of the installed notifier under another app id, built, signed, placed and started the same way, showed the desk icon in System Settings › Notifications and in its notification. So the bundle is fine. Notification Center's entry for `local.agent-office.notifier`, made on 12/4/2026 before the bundle had an icon, still holds a blank one, and macOS offers no way to remove an app's entry, only to switch it off.

**Goal:** notifications show the app icon, through a fresh Notification Center entry.

## What Changes

- **New app id.** The notifier's bundle id becomes `local.agent-office.notify`, in `macos/notifier/Info.plist` and in the signing pin `macos/signing/notifier.req` (the release workflow and `src/signing.rs` read it). The bundle's name, path and executable are unchanged, so `service install` replaces it in place and re-registers that path with LaunchServices under the new id.
- **One more permission.** macOS treats the new id as a new app: after installing, Agent Office asks for notification permission (or is listed switched off) once more. The old entry stays in System Settings, where it can be switched off. The README says so.

## Capabilities

### Modified Capabilities

- `notifications`: Clicking Opens the Page names the new id (and the signing a release build uses).
- `service-lifecycle`: Notifier Bundle Version no longer claims a higher version refreshes the icon.

## Impact

- **Changed:** `macos/notifier/Info.plist`, `macos/signing/notifier.req`, `README.md`, and the comments in `macos/notifier/build.sh` and `stamp-version.sh`.
- **Tests:** `crates/agent-office/tests/notifier_bundle.rs` (`notifier_bundle_id_is_notify`), `crates/agent-office/src/signing.rs` (`signing_requirements_pin_committed_certificate`).
- **Records:** the archived `fix-notifier-icon-version` and `add-release-builds` get their live-check notes and ticks.
- **Later:** `add-self-update` verifies a downloaded notifier against the running binary's `NOTIFIER_REQ`; every build from this change on pins the new id, and self-update isn't built yet, so no installed updater pins the old one.
