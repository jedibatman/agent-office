## ADDED Requirements

### Requirement: Signed Update Feed
After publishing, the workflow SHALL write the release's channel manifest (`prerelease.json` for a prerelease, `stable.json` for a stable tag, which also replaces `prerelease.json` when newer), sign it with the update key in minisign format, verify it against the committed public key, and only then upload it and its `.minisig` to the `update-feed` release, creating that release if missing. The secret key SHALL stay in the runner's temp folder and be removed.

#### Scenario: Prerelease manifest (`feed_writes_prerelease_manifest`)
- **WHEN** a prerelease `0.2.0-pre.4` is published
- **THEN** `prerelease.json` names `0.2.0-pre.4` with the tarball's `sha256`, `size`, tag, asset and release download URL, and is uploaded with its `.minisig`

#### Scenario: Stable moves Prerelease forward (`feed_stable_tag_moves_prerelease_forward`)
- **WHEN** a stable `0.2.0` is published while `prerelease.json` names `0.2.0-pre.4`
- **THEN** both `stable.json` and `prerelease.json` name `0.2.0`

#### Scenario: Newer prerelease kept (`feed_stable_tag_keeps_newer_prerelease`)
- **WHEN** a stable `0.2.0` is published while `prerelease.json` names `0.2.1-pre.1`
- **THEN** only `stable.json` changes

#### Scenario: Verified before upload (`feed_uploads_only_after_verify`)
- **WHEN** the signature doesn't verify against the committed public key
- **THEN** the step fails and nothing is uploaded

#### Scenario: Version order (`feed_versions_compare_as_semver`)
- **WHEN** the script compares `0.2.0-pre.10` with `0.2.0-pre.9`, and `0.2.0` with `0.2.0-pre.9`
- **THEN** the first of each pair is newer

## MODIFIED Requirements

### Requirement: Release Workflow Guards
The release workflow SHALL fail without publishing when a tag's version differs from GitVersion's, and SHALL publish nothing when the release already exists. After a prerelease it SHALL delete prereleases older than the newest 20, with their tags, and SHALL never delete a stable release. Pruning SHALL count and delete only releases tagged `v<version>`, so it never deletes `update-feed`.

#### Scenario: Tag mismatch (`workflow_fails_on_tag_version_mismatch`)
- **WHEN** a pushed tag's version differs from the version GitVersion works out for that commit
- **THEN** the job fails and no release is created

#### Scenario: Repeated version (`workflow_fails_on_repeated_version`)
- **WHEN** a release `v<version>` already exists on a different commit
- **THEN** the job fails and nothing is published; on the same commit (a re-run) it ends successfully without publishing

#### Scenario: Pruning (`workflow_keeps_newest_twenty_prereleases`)
- **WHEN** a prerelease is published and 21 prereleases exist
- **THEN** the oldest prerelease and its tag are deleted and every stable release is kept

#### Scenario: Feed spared (`prune_never_deletes_update_feed`)
- **WHEN** pruning runs while `update-feed` is the oldest prerelease
- **THEN** `update-feed` is kept and the 20 newest `v<version>` prereleases are kept
