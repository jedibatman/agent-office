# release-delivery Specification

## Purpose

How agent-office is versioned, built, signed and published as GitHub releases, and how a release is installed: semver from git, a prerelease for merges to `main`, a stable release for each `vX.Y.Z` tag, and the guards that keep a wrong or repeated version from being published.

## Requirements

### Requirement: Versions From Git
Every build SHALL carry one semver version. A build given `AGENT_OFFICE_VERSION` SHALL use it and SHALL fail when it is not valid semver; a build without it SHALL be a dev build versioned `0.0.0-dev+<short commit>`, or `0.0.0-dev` when the commit can't be read. Release versions SHALL come from GitVersion: a commit on `main` without a stable tag SHALL get a prerelease version labelled `pre`, and a commit carrying a `vX.Y.Z` tag SHALL get exactly `X.Y.Z`.

#### Scenario: Stamped build (`build_uses_stamped_version`)
- **WHEN** the binary is built with `AGENT_OFFICE_VERSION=0.1.0-pre.3`
- **THEN** `agent-office --version` prints `agent-office 0.1.0-pre.3`

#### Scenario: Dev build (`dev_build_version_sorts_below_releases`)
- **WHEN** the binary is built without `AGENT_OFFICE_VERSION`
- **THEN** its version starts with `0.0.0-dev` and sorts below `0.1.0-pre.1` by semver precedence

#### Scenario: Bad stamp (`build_refuses_invalid_version`)
- **WHEN** the version stamp is not valid semver
- **THEN** the build fails

### Requirement: Release Workflow
A push to `main` that changes more than docs (where files under `plugin/` are never docs) SHALL publish a GitHub prerelease `v<version>` (for the newest push of a burst: a run still waiting is replaced by a newer push), and a pushed `vX.Y.Z` tag SHALL publish a stable release, each built on Apple Silicon from that commit and smoke-tested before it is published.

#### Scenario: Merge publishes a prerelease (`workflow_main_push_publishes_prerelease`)
- **WHEN** a merge that changes code lands on `main`
- **THEN** a release `v<version>` marked prerelease appears with the tarball and its checksum

#### Scenario: Tag publishes stable (`workflow_tag_publishes_stable`)
- **WHEN** the owner pushes `v0.1.0` on a commit of `main`
- **THEN** a release `v0.1.0` not marked prerelease appears

#### Scenario: Docs only (`workflow_skips_docs_only_push`)
- **WHEN** a merge changes only files under `docs/`, `openspec/` or Markdown files outside `plugin/`
- **THEN** no build runs, while a change to `plugin/skills/agent-office/SKILL.md` still builds

### Requirement: Release Workflow Guards
The release workflow SHALL fail without publishing when a tag's version differs from GitVersion's, and SHALL publish nothing when the release already exists. After a prerelease it SHALL delete prereleases older than the newest 20, with their tags, and SHALL never delete a stable release.

#### Scenario: Tag mismatch (`workflow_fails_on_tag_version_mismatch`)
- **WHEN** a pushed tag's version differs from the version GitVersion works out for that commit
- **THEN** the job fails and no release is created

#### Scenario: Repeated version (`workflow_fails_on_repeated_version`)
- **WHEN** a release `v<version>` already exists on a different commit
- **THEN** the job fails and nothing is published; on the same commit (a re-run) it ends successfully without publishing

#### Scenario: Pruning (`workflow_keeps_newest_twenty_prereleases`)
- **WHEN** a prerelease is published and 21 prereleases exist
- **THEN** the oldest prerelease and its tag are deleted and every stable release is kept

### Requirement: Release Contents
A release SHALL hold `agent-office-<version>-aarch64-apple-darwin.tar.gz`, containing `agent-office-<version>/bin/agent-office` and `agent-office-<version>/notifier/AgentOfficeNotifier.app`, and `agent-office-<version>-aarch64-apple-darwin.tar.gz.sha256`. The binary SHALL embed the web UI and the plugin. The binary and the notifier SHALL be signed with the project's certificate and SHALL satisfy the code requirements committed in `macos/signing/`.

#### Scenario: Signed with the pinned identity (`release_satisfies_committed_requirements`)
- **WHEN** the workflow's smoke test runs `codesign --verify --strict` with the committed requirements
- **THEN** both the binary and the notifier pass

### Requirement: Install From a Release
Unpacking a release tarball and running its `bin/agent-office service install` SHALL install the service, the notifier and the plugin exactly as a source build's install does.

#### Scenario: Install from the tarball (`install_from_release_layout`)
- **WHEN** `service install` runs from a binary whose folder has `../notifier/AgentOfficeNotifier.app` beside it, as in the tarball
- **THEN** the binary, the notifier and the plugin are installed into the home and the service starts
