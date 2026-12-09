# Proposal: Restructure the Docs and Add Architecture Docs

## Why

The repo explains what agent-office should become (the 12/3/2026 design spec, OpenSpec specs) but not how it is built. There is no architecture or development doc, so a new contributor, human or agent, has to rebuild the system's shape from code and about ten archived `design.md` files. The docs that do exist have drifted: the README is the whole manual plus about 110 lines of rollback SQL, its status line stops at UX polish, the roadmap doubles as a change log, and the design spec still describes models the code dropped (Keychain secrets, WebSocket resume, per-version unattended confirmation). A docs audit and an architecture map from code (12/9/2026) back each point.

## What Changes

- **New architecture docs** in `docs/architecture/`: an overview (purpose and scope, components, runtime topology diagram, domain model, design choices as built, known gaps) and pages for runtime, storage, flows and security, with Mermaid diagrams. They describe the code as it is and link into `openspec/specs/` for requirements rather than restating them.
- **README cut to an entry point** (about 60 lines). Its content moves to `docs/guide.md` (using agent-office), `docs/operations.md` (install, upgrade, files, logs, troubleshooting, releasing) and the new `docs/development.md` (layout, build, every test command, conventions). One plugin install path. The "Going Back" rollback SQL is deleted; fail forward is the policy, and migrations already keep a `.pre-vN` copy.
- **Design spec removed.** `docs/specs/2026-12-03-agent-office-design.md` is deleted; what is still true (why, goals, non-goals) moves into the architecture overview. Git history keeps the rest. **BREAKING** for anything that links to it: the clean-room rule, `openspec/config.yaml` and the `switch-over-trial` proposal are repointed.
- **`AGENTS.md` holds the agent instructions**; `CLAUDE.md` imports it with `@AGENTS.md`. It adds a docs-upkeep rule (a change that alters what a doc describes updates that doc in the same PR) and an interim rule for migration numbers.
- **Roadmap cut to a forward table** plus a Done list that links every archived change; done slice plans are dropped (they live in the archive).
- **Decisions index** in `docs/decisions/README.md`: decision 0001 and the D-numbered decisions in archived changes. No retroactive ADRs.
- **Link check:** `scripts/docs/check-links.sh` checks that every relative link in the living docs resolves, with its own tests.
- **Small fixes:** `DESIGN.md` retitled Visual Design System; TL;DRs on two reference docs and a date on the `it-ux` gap table; the `browser-ui` spec's Purpose counts eight page types.

## Capabilities

### New Capabilities

None. This change adds no product behaviour.

### Modified Capabilities

- `claude-code-plugin`: "User-Scope Install" (which required README steps) is replaced by "User-Scope Install From the Plugin Folder", which requires them in `docs/operations.md`; test `operations_gives_user_scope_install`.
- `service-lifecycle`: "Going Back Before Block Pages" (a README downgrade procedure) is replaced by "Schema-5 Rollback Fixture", which keeps the tested SQL without a supported downgrade (D4); test `rollback_v6_fixture_restores_v5_schema`.

The `browser-ui` Purpose line is corrected in place (Purpose text, not a requirement).

## Impact

- **Docs:** `README.md`, `AGENTS.md` (new), `CLAUDE.md`, `DESIGN.md` (heading only), `docs/**`, `openspec/config.yaml`, `openspec/specs/browser-ui/spec.md` (Purpose), `openspec/changes/switch-over-trial/proposal.md` (one link).
- **Tooling:** `scripts/docs/check-links.sh` and `scripts/docs/test.sh` (new). Not under the release workflow's doc-only path filter, so the merge builds one prerelease.
- **No product code, schema, API or plugin change.** Two test files change with the content they read (design D11): `crates/ao-core/tests/db.rs`, `crates/agent-office/tests/plugin_files.rs`.
- **Follow-ups, separate changes:** replace the counted schema version with named migrations (fixes the `add-self-update` schema 6 collision); run tests in CI before publishing; prune `sessions` and `deleted_pages`; complete `web/THIRD-PARTY-NOTICES.md`; make code comments that cite "design Dn" name their change; decide whether `scripts/docs/` joins the release workflow's doc-only path filter.
