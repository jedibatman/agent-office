# Proposal: Fix the Notifier Icon Version

## Why

Mac notifications from agent-office still show a blank icon, though the notifier bundle has carried the app icon since 12/5/2026 and `service install` registers each new copy with LaunchServices. LaunchServices has the icon (one record, `icons: Contents/Resources/AppIcon.icns`), and the icon file renders correctly. Notification Center keeps an app's icon until it sees a higher bundle version. The notifier first posted on 12/4/2026 with no icon and `CFBundleVersion` `1`; the icon arrived with the version still `1`, and every release since has stamped `0.1.0` (the semver core), which compares below `1` and never changes between prereleases. So Notification Center has never seen a newer bundle, and it keeps the blank icon.

**Goal:** every notifier build carries a bundle version that only grows, starting above `1`, so Notification Center picks up the icon on the next install.

## What Changes

- **A growing build number.** The notifier's `CFBundleVersion` becomes the repo's commit count (`git rev-list --count HEAD`), for release and source builds alike. Commits are counted only in a full clone of this repo; a release build fails when it can't count them; a source build without git keeps the plist's own version and warns.
- **Unchanged:** `CFBundleShortVersionString` is still the semver core, and `AgentOfficeVersion` still holds the whole version.
- The stamping moves from `macos/notifier/build.sh` into `macos/notifier/stamp-version.sh`, so it can be tested without building the app.

## Capabilities

### New Requirements

- `service-lifecycle`: Notifier Bundle Version.

## Impact

- **Changed code:** `macos/notifier/build.sh`, new `macos/notifier/stamp-version.sh`.
- **Tests:** `crates/agent-office/tests/notifier_bundle.rs`.
- **Workflow:** none; the release job already checks out the full history.
- **Not proven by tests:** that Notification Center refreshes the icon. The live check after the merge confirms it on this Mac. The tests count commits in the checkout they run in, so they need a full clone of this repo.
