## MODIFIED Requirements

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

#### Scenario: Main moves past the tag (`workflow_tag_run_versions_the_tagged_commit`)
- **WHEN** the owner pushes `v0.1.0` and another commit lands on `main` before the run starts
- **THEN** the run works out `0.1.0` for the tagged commit, as it does when `main` still ends there

### Requirement: Release Workflow
A push to `main` that changes more than docs (where files under `plugin/` and `THIRD-PARTY-NOTICES.md` are never docs) SHALL publish a GitHub prerelease `v<version>` (for the newest push of a burst: a run still waiting is replaced by a newer push), and a pushed `vX.Y.Z` tag SHALL publish a stable release once its tests pass, each built on Apple Silicon from that commit and smoke-tested before it is published. A run started by hand SHALL publish only from `main` or a `vX.Y.Z` tag.

#### Scenario: Merge publishes a prerelease (`workflow_main_push_publishes_prerelease`)
- **WHEN** a merge that changes code lands on `main`
- **THEN** a release `v<version>` marked prerelease appears with the tarball and its checksum

#### Scenario: Tag publishes stable (`workflow_tag_publishes_stable`)
- **WHEN** the owner pushes `v0.1.0` on a commit of `main` and its tests pass
- **THEN** a release `v0.1.0` not marked prerelease appears

#### Scenario: Docs only (`workflow_skips_docs_only_push`)
- **WHEN** a merge changes only files under `docs/`, `openspec/` or Markdown files outside `plugin/`, other than `THIRD-PARTY-NOTICES.md`
- **THEN** no build runs, while a change to `plugin/skills/agent-office/SKILL.md` or `THIRD-PARTY-NOTICES.md` still builds

#### Scenario: Started by hand (`workflow_runs_by_hand_only_from_main`)
- **WHEN** the owner starts the workflow by hand on `main`, on another branch, or on a prerelease tag
- **THEN** on `main` it publishes as a push would, building the newest commit even if it changed only docs; on the other branch or the prerelease tag it fails and publishes nothing

## ADDED Requirements

### Requirement: Stable Releases Are Tested First
A tag run SHALL run the Rust, Swift, web, browser and script test suites on the tagged commit, and SHALL publish nothing unless all of them pass. The tests SHALL run in jobs that hold no secret and only read the repo. The owner SHALL be able to start the same tests by hand on any branch. A push to `main` SHALL publish its prerelease without them.

#### Scenario: Tag runs wait for the tests (`workflow_tests_gate_only_a_tag`)
- **WHEN** a tag is pushed and a test fails, or the tests are cancelled
- **THEN** nothing is built or published, while a push to `main` skips the tests and still publishes its prerelease and feed

#### Scenario: Every suite runs (`workflow_tests_run_every_suite`)
- **WHEN** the test workflow runs
- **THEN** it runs each test command that `docs/development.md` lists, except the notices check, which the release job runs

#### Scenario: No secret near the tests (`workflow_tests_hold_no_secret`)
- **WHEN** the test workflow runs
- **THEN** it names no secret and no environment, and its token can only read the repo

### Requirement: Stable Release Notes
A stable release SHALL carry the text of `docs/releases/<version>.md` from the tagged commit as its notes. When that file is missing or blank, the release SHALL still be published, with GitHub's generated list of changes.

#### Scenario: Written notes (`workflow_stable_release_uses_written_notes`)
- **WHEN** a stable `0.2.0` is published and `docs/releases/0.2.0.md` exists
- **THEN** the release's notes are that file, and when the file is missing or blank they are GitHub's generated list

### Requirement: Stable Never Replaces Newer Code
A tag run SHALL fail without publishing when a prerelease that sorts below its version comes from a commit the tagged commit doesn't contain, since the Macs that run that prerelease would be offered older code. A re-run of a stable release that is already out SHALL still rebuild the feed.

#### Scenario: Tag behind its own prerelease (`guard_refuses_a_stable_tag_behind_its_prerelease`)
- **WHEN** `v0.2.0` is pushed on a commit older than the one `v0.2.0-pre.9` was built from
- **THEN** the run fails, names that prerelease, and publishes nothing; a `v0.1.1-pre.9` stops it the same way, and a `v0.2.1-pre.1` doesn't
