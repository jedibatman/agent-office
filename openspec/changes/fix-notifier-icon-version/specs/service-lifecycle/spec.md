## ADDED Requirements

### Requirement: Notifier Bundle Version
Every notifier build SHALL set the bundle's `CFBundleVersion` to the repo's commit count, so it grows with each commit and Notification Center refreshes the helper's icon. A build with `AGENT_OFFICE_VERSION` set SHALL also set `CFBundleShortVersionString` to its MAJOR.MINOR.PATCH and `AgentOfficeVersion` to the whole version, and SHALL fail when it can't count the commits; a build without it SHALL keep the plist's own version, with a warning, when it can't.

#### Scenario: Stamped build (`stamped_notifier_bundle_version_is_the_commit_count`)
- **WHEN** the notifier's plist is stamped with `AGENT_OFFICE_VERSION=0.1.0-pre.7` in a full clone
- **THEN** `CFBundleVersion` is the commit count (above `1`), `CFBundleShortVersionString` is `0.1.0` and `AgentOfficeVersion` is `0.1.0-pre.7`

#### Scenario: Source build (`unstamped_notifier_bundle_version_is_the_commit_count`)
- **WHEN** the notifier's plist is stamped without `AGENT_OFFICE_VERSION` in a full clone
- **THEN** `CFBundleVersion` is the commit count
