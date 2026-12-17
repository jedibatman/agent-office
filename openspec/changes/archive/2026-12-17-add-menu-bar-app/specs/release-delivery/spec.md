## MODIFIED Requirements

### Requirement: Release Carries the Licence and Notices
The release tarball SHALL carry `agent-office-<version>/LICENSE` and `agent-office-<version>/THIRD-PARTY-NOTICES.md`, identical to the committed files, beside the app.

#### Scenario: Licence and notices travel with the binary (`release_carries_licence_and_notices`)
- **WHEN** the workflow unpacks the tarball it built to check it
- **THEN** `LICENSE` and `THIRD-PARTY-NOTICES.md` are in the release folder, the same as the committed files

## REMOVED Requirements

### Requirement: Release Contents
**Reason**: A release now ships one app, not a binary and a separate notifier bundle.
**Migration**: `mac-app`: "Release Holds the App" and "One App Holds Agent Office".

### Requirement: Install From a Release
**Reason**: The release's installer is the `agent-office` inside the app.
**Migration**: `mac-app`: "Release Holds the App".
