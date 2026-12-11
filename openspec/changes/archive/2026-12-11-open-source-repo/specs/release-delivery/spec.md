## ADDED Requirements

### Requirement: Release Carries the Licence and Notices
The release tarball SHALL carry `agent-office-<version>/LICENSE` and `agent-office-<version>/THIRD-PARTY-NOTICES.md`, identical to the committed files, beside the binary and the notifier.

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

## MODIFIED Requirements

### Requirement: Release Workflow
A push to `main` that changes more than docs (where files under `plugin/` and `THIRD-PARTY-NOTICES.md` are never docs) SHALL publish a GitHub prerelease `v<version>` (for the newest push of a burst: a run still waiting is replaced by a newer push), and a pushed `vX.Y.Z` tag SHALL publish a stable release, each built on Apple Silicon from that commit and smoke-tested before it is published.

#### Scenario: Merge publishes a prerelease (`workflow_main_push_publishes_prerelease`)
- **WHEN** a merge that changes code lands on `main`
- **THEN** a release `v<version>` marked prerelease appears with the tarball and its checksum

#### Scenario: Tag publishes stable (`workflow_tag_publishes_stable`)
- **WHEN** the owner pushes `v0.1.0` on a commit of `main`
- **THEN** a release `v0.1.0` not marked prerelease appears

#### Scenario: Docs only (`workflow_skips_docs_only_push`)
- **WHEN** a merge changes only files under `docs/`, `openspec/` or Markdown files outside `plugin/`, other than `THIRD-PARTY-NOTICES.md`
- **THEN** no build runs, while a change to `plugin/skills/agent-office/SKILL.md` or `THIRD-PARTY-NOTICES.md` still builds
