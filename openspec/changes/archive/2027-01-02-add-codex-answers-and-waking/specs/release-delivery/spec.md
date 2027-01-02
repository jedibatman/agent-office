## MODIFIED Requirements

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
