## MODIFIED Requirements

### Requirement: Signed Update Feed
After the release job succeeds, having published or found its release already out on the same commit, a separate `feed` job, on Linux and the only one given the update signing secret, SHALL rebuild `stable.json` (newest stable release) and `prerelease.json` (newest release of either kind) from the published `v<version>` releases, hashing each tarball, sign what changed in minisign format, verify it against a committed public key, and only then upload it with its `.minisig` to `update-feed`.

#### Scenario: Prerelease manifest (`feed_writes_prerelease_manifest`)
- **WHEN** a prerelease `0.2.0-pre.4` is the newest release
- **THEN** `prerelease.json` names `0.2.0-pre.4` with the tarball's `sha256` and `size`, its tag, asset and release download URL, and is uploaded with its `.minisig`

#### Scenario: Stable moves Prerelease forward (`feed_stable_tag_moves_prerelease_forward`)
- **WHEN** a stable `0.2.0` is published while the newest prerelease is `0.2.0-pre.4`
- **THEN** both `stable.json` and `prerelease.json` name `0.2.0`

#### Scenario: Newer prerelease kept (`feed_stable_tag_keeps_newer_prerelease`)
- **WHEN** a stable `0.2.0` is published while `0.2.1-pre.1` is out
- **THEN** `stable.json` names `0.2.0` and `prerelease.json` still names `0.2.1-pre.1`

#### Scenario: Rebuild is idempotent (`feed_rebuild_skips_unchanged_manifests`)
- **WHEN** the feed job runs again with no new release and the published signatures verify
- **THEN** nothing is signed or uploaded

#### Scenario: Re-run repairs the feed (`guard_reports_released_on_rerun`)
- **WHEN** the guard sees a re-run of a release already out on the same commit
- **THEN** it writes `publish=false` and `released=true`, so the feed job runs

#### Scenario: Verified before upload (`feed_uploads_only_after_verify`)
- **WHEN** the signature verifies against no key in the committed key file
- **THEN** the job fails and nothing is uploaded

#### Scenario: Any listed key (`feed_verifies_against_any_listed_key`)
- **WHEN** the key file holds two keys and the secret matches the second
- **THEN** the signature verifies and the manifest is uploaded

#### Scenario: Wrong repo (`feed_refuses_other_repo`)
- **WHEN** `GITHUB_REPOSITORY` differs from `AGENT_OFFICE_REPO`
- **THEN** the job fails before signing anything

#### Scenario: Version order (`feed_versions_compare_as_semver`)
- **WHEN** the script compares `0.2.0-pre.10` with `0.2.0-pre.9`, and `0.2.0` with `0.2.0-pre.9`
- **THEN** the first of each pair is newer

#### Scenario: No Mac needed (`workflow_feed_job_alone_holds_signing_secret`)
- **WHEN** the release job has succeeded and GitHub has no free Mac
- **THEN** the feed job still runs, because it asks for a fixed Ubuntu version

#### Scenario: Pinned signing tool (`workflow_feed_job_pins_minisign`)
- **WHEN** the downloaded minisign archive doesn't match the SHA-256 in the workflow
- **THEN** the job fails before the archive is unpacked or run, in a step that holds no secret
