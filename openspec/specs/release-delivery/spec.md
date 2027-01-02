# release-delivery Specification

## Purpose

How agent-office is versioned, built, signed and published as GitHub releases (installing one is in `mac-app`): semver from git, a prerelease for merges to `main`, a stable release for each `vX.Y.Z` tag, and the guards that keep a wrong or repeated version from being published.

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

#### Scenario: Main moves past the tag (`workflow_tag_run_versions_the_tagged_commit`)
- **WHEN** the owner pushes `v0.1.0` and another commit lands on `main` before the run starts
- **THEN** the run works out `0.1.0` for the tagged commit, as it does when `main` still ends there

### Requirement: Release Workflow
A push to `main` that changes more than docs (files under `plugin/` or `codex/` and `THIRD-PARTY-NOTICES.md` are never docs) SHALL publish a GitHub prerelease `v<version>` (for the newest push of a burst: a run still waiting is replaced by a newer push), and a pushed `vX.Y.Z` tag SHALL publish a stable release once its tests pass, each built on Apple Silicon from that commit and smoke-tested before it is published. A run started by hand SHALL publish only from `main` or a `vX.Y.Z` tag.

#### Scenario: Merge publishes a prerelease (`workflow_main_push_publishes_prerelease`)
- **WHEN** a merge that changes code lands on `main`
- **THEN** a release `v<version>` marked prerelease appears with the tarball and its checksum

#### Scenario: Tag publishes stable (`workflow_tag_publishes_stable`)
- **WHEN** the owner pushes `v0.1.0` on a commit of `main` and its tests pass
- **THEN** a release `v0.1.0` not marked prerelease appears

#### Scenario: Docs only (`workflow_skips_docs_only_push`)
- **WHEN** a merge changes only files under `docs/`, `openspec/` or Markdown files outside `plugin/` and `codex/`, other than `THIRD-PARTY-NOTICES.md`
- **THEN** no build runs, while a change to `plugin/skills/agent-office/SKILL.md`, `codex/skill-parts.md` or `THIRD-PARTY-NOTICES.md` still builds

#### Scenario: Started by hand (`workflow_runs_by_hand_only_from_main`)
- **WHEN** the owner starts the workflow by hand on `main`, on another branch, or on a prerelease tag
- **THEN** on `main` it publishes as a push would, building the newest commit even if it changed only docs; on the other branch or the prerelease tag it fails and publishes nothing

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

### Requirement: Release Carries the Licence and Notices
The release tarball SHALL carry `agent-office-<version>/LICENSE` and `agent-office-<version>/THIRD-PARTY-NOTICES.md`, identical to the committed files, beside the app.

#### Scenario: Licence and notices travel with the binary (`release_carries_licence_and_notices`)
- **WHEN** the workflow unpacks the tarball it built to check it
- **THEN** `LICENSE` and `THIRD-PARTY-NOTICES.md` are in the release folder, the same as the committed files

### Requirement: Third-Party Notices Stay Current
`THIRD-PARTY-NOTICES.md` SHALL name every third-party package the release ships (Cargo packages reachable through normal dependencies for `aarch64-apple-darwin`; the web UI's production packages, plus `vite` and `@vitejs/plugin-vue`) with its version and licence expression, then each distinct licence text once. `sh scripts/release/notices.sh` SHALL write it; with `--check` it SHALL exit 1 and show the difference when the file is stale. The release workflow SHALL run the check before building.

#### Scenario: Every package is listed (`notices_list_every_shipped_package`)
- **WHEN** `notices.sh` runs on a Cargo graph with a normal, a dev and a build dependency, and on a web list with two production packages, whose full list adds `vite`, `@vitejs/plugin-vue` and another dev package
- **THEN** the file names the normal dependency, both production web packages, `vite` and `@vitejs/plugin-vue` with their licence expressions, and not the Cargo dev or build dependency or the other web dev package

#### Scenario: Shared licence texts appear once (`notices_print_each_licence_text_once`)
- **WHEN** two packages ship the same licence text
- **THEN** that text appears once, under the names of both packages

#### Scenario: A missing licence file uses the standard text (`notices_fill_missing_text_from_template`)
- **WHEN** a package ships no licence file (or only a blank one) and its licence has a template
- **THEN** the template's text appears for it with its authors as the copyright line; with no template the script exits 1 naming the package (`notices_fail_without_text`)

#### Scenario: A package that names no authors is still credited (`notices_name_authors_when_none_given`)
- **WHEN** a package ships no licence file, its licence has a template, and it names no authors
- **THEN** the template's copyright line reads "the <name> authors"

#### Scenario: A stale file fails the check (`notices_check_fails_when_stale`)
- **WHEN** a dependency changes and `notices.sh --check` runs against the old file
- **THEN** it exits 1 and prints the difference; against a fresh file it exits 0

#### Scenario: A failing tool stops the script (`notices_stop_when_a_tool_fails`)
- **WHEN** `cargo metadata` or `pnpm licenses list` exits non-zero, or prints output that isn't the JSON expected, lists no packages, gives a package no folder, or leaves out `vite` or `@vitejs/plugin-vue` from the full list
- **THEN** `notices.sh` exits non-zero and leaves `THIRD-PARTY-NOTICES.md` as it was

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

### Requirement: Pull Requests Run the Suites on Linux
Every pull request SHALL run, on a Linux runner, each test command that `docs/development.md` lists, except the Mac app's Swift tests and the third-party notices check. A failed command SHALL fail the check without keeping the later ones from running. The check SHALL hold no secret and only read the repo, and a newer push to the same pull request SHALL replace a run in progress. A Rust or browser test that can't run on Linux SHALL say why where it is ignored or skipped.

#### Scenario: Every Linux suite runs (`workflow_pr_runs_every_linux_suite`)
- **WHEN** a test command is added to the table in `docs/development.md` and not to `pr.yml`
- **THEN** `scripts/release/test.sh` fails and names the command

#### Scenario: The check can't be weakened unnoticed (`workflow_pr_guard_refuses_a_weaker_check`)
- **WHEN** `pr.yml` is changed so that some pull requests don't start it, its one job has another name or runner, or a step can be skipped or can fail quietly
- **THEN** `scripts/release/test.sh` fails

#### Scenario: A stray `only` (`forbidOnly` in `web/playwright.config.ts`)
- **WHEN** a browser test is left marked `only` and the suite runs on GitHub
- **THEN** the suite fails instead of running that test alone

#### Scenario: No secret near a pull request (`workflow_pr_holds_no_secret`)
- **WHEN** the pull request workflow runs, also for a pull request from a fork
- **THEN** it names no secret and no environment, its token can only read the repo, and its actions are the ones `release.yml` pins
