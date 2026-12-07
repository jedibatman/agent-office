## ADDED Requirements

### Requirement: Notifier Bundle Version
Every notifier build SHALL set `CFBundleVersion` to the commit count of its own full clone of this repo, so Notification Center refreshes the helper's icon. A build with `AGENT_OFFICE_VERSION` SHALL also set `CFBundleShortVersionString` to its MAJOR.MINOR.PATCH and `AgentOfficeVersion` to the whole version, and SHALL fail when it can't count; a build without it SHALL warn and keep the plist's version.

#### Scenario: Stamped build (`stamped_notifier_bundle_version_is_the_commit_count`)
- **WHEN** the notifier's plist is stamped with `AGENT_OFFICE_VERSION=0.1.0-pre.7` in a full clone
- **THEN** `CFBundleVersion` is the commit count (above `1`), `CFBundleShortVersionString` is `0.1.0` and `AgentOfficeVersion` is `0.1.0-pre.7`

#### Scenario: Source build (`unstamped_notifier_bundle_version_is_the_commit_count`)
- **WHEN** the notifier's plist is stamped without `AGENT_OFFICE_VERSION` in a full clone
- **THEN** `CFBundleVersion` is the commit count

#### Scenario: Outside the repo (`notifier_stamp_outside_the_repo_fails_only_when_stamped`)
- **WHEN** the stamp runs on a copy of the script and plist outside any clone of this repo
- **THEN** with `AGENT_OFFICE_VERSION` set it fails, and without it it succeeds and `CFBundleVersion` stays `1`
