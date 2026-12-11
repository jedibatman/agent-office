## REMOVED Requirements

### Requirement: Release Contents
**Reason**: A release now ships one app, not a binary and a separate notifier bundle.
**Migration**: `mac-app`: "Release Holds the App" and "One App Holds Agent Office".

### Requirement: Install From a Release
**Reason**: The release's installer is the `agent-office` inside the app.
**Migration**: `mac-app`: "Release Holds the App".
