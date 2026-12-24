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
- **THEN** the release's notes are that file, and without the file they are GitHub's generated list
