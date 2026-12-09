# Tasks: Restructure the Docs and Add Architecture Docs

## 1. Link Check (Tier T1)

- [x] 1.1 `scripts/docs/test.sh`: tests `ok_when_all_links_resolve`, `reports_missing_file`, `reports_missing_folder`, `ignores_any_url_scheme` (`https:`, `mailto:`, `javascript:`), `ignores_same_file_anchor`, `strips_anchor_before_checking`, `ignores_code_spans_and_fences`, `checks_reference_definitions`, `checks_images`, `ignores_openspec_changes`, `resolves_relative_to_the_linking_file`, each on a fixture tree in a temp folder. They fail before 1.2 exists.
- [x] 1.2 `scripts/docs/check-links.sh` per design Global Constraints (link check scope) and Interfaces. Test: `sh scripts/docs/test.sh` all PASS. Beyond the design: a leading `/` resolves from root, `%20` decodes to a space, a `?query` is stripped like an anchor, `//host` targets are skipped, a target in the wrong case or outside root counts as broken, and a missing root or unreadable file exits 2.
- [x] 1.3 Group gate: `sh scripts/docs/test.sh` passes; `sh scripts/docs/check-links.sh` on the unchanged docs reports nothing, or only links this change removes (list them here). Result (12/9/2026): `sh scripts/docs/test.sh` 15 of 15 PASS (after review fixes, 92c6630); `sh scripts/docs/check-links.sh` checked 65 relative links in 26 files and reported nothing (exit 0).

## 2. Architecture Docs (Tier T1; parallel with group 3)

Links only to group 2's own pages, `openspec/specs/`, `docs/reference/` and source files (design Interfaces).

- [ ] 2.1 `docs/architecture/README.md`: TL;DR; Purpose and Scope per D5 (why, with It's behaviour stated briefly and linked to `docs/reference/`; goals; non-goals and anti-goals; approaches considered; performance targets; one page, one tool); component map (crates and their modules, web app, plugin hooks and skill, notifier, release tooling); runtime topology diagram; domain model and glossary (page, page type, version, state, answer and its kinds, session, claim, run, Waiting on You, work board); Design Choices as built (at-least-once delivery, token file, SSE re-read on reconnect, single fixed port, page-type list kept in several places, reliance on Claude Code session files, hooks run the first `agent-office` on PATH, install restarts the service); Known Gaps (counted schema version per D6, no tests in CI before publishing, `sessions` and `deleted_pages` never pruned, `web/THIRD-PARTY-NOTICES.md` incomplete, code comments citing "design Dn" without the change); links to the other architecture pages and to `openspec/specs/`. Test: each fact names its source file; reviewer maps every still-true section of `docs/specs/2026-12-03-agent-office-design.md` to here, `runtime.md` or task 5.1.
- [ ] 2.2 `docs/architecture/runtime.md`: processes and who starts them; LaunchAgent; files in the home and outside it; the Unix socket and TCP listeners, including the refused 4700–4741 range and why; startup order; live updates (event bus, SSE, one leader tab, resync); timers and sweeps. Test: values match `crates/agent-office/src/paths.rs`, `launchd.rs`, `service/mod.rs`, `crates/ao-core/src/events.rs`, `web/src/live.ts`.
- [ ] 2.3 `docs/architecture/storage.md`: engine and settings, the store thread, tables with an ER diagram, migrations and the `rebuild` backup, schema version and the concurrent-branch hazard (D6), retention per table. Test: tables match `crates/ao-core/src/migrations/*.sql`; retention matches `answers.rs`, `service/mod.rs`.
- [ ] 2.4 `docs/architecture/flows.md`: sequence diagrams for publish → answer → delivery (hooks, `take`, background `wait`, Stop hook) and unattended reopen with its guards; a state diagram for the answer lifecycle; prose for live state patch, delete, install and upgrade, and the release pipeline. Test: each step names its file and function.
- [ ] 2.5 `docs/architecture/security.md`: threat model; socket auth; TCP Host/Origin/header guard; session cookie; pairing; CSP and headers; report rendering and sanitising; what logs hold. Test: matches `crates/agent-office/src/service/auth.rs` (or wherever the socket check lives), `browser_auth.rs`, `shell.rs`, `cli/open.rs`, `web/src/report/sanitize.ts`.
- [ ] 2.6 Group gate: `sh scripts/docs/check-links.sh` reports no broken link in `docs/architecture/`; every Mermaid diagram checked by the method settled on the plan page.

## 3. Guide, Operations, Development and README (Tier T1; parallel with group 2)

Links only to group 3's own files, `openspec/specs/`, `docs/roadmap.md`, `docs/reference/`, `DESIGN.md` and source files; `AGENTS.md` named in backticks (design Interfaces).

- [x] 3.1 `docs/guide.md`: README's Use intro (what `service install` sets up, pairing, the 30-day sign-in) and its Use sections (page list, page types, reports and charts, answering, deleting, notifications, unattended reopen, removing a paired browser), with a TL;DR. Test: every Use subsection in `main`'s README has a home here.
- [x] 3.2 `docs/operations.md` (D1, D4): install from a release; the single plugin install path, `<home>/claude-plugin` (per `crates/agent-office/src/plugin_install.rs`), including the one-time project-scope uninstall for older setups; upgrade (a new release's `service install` refreshes the plugin); back up, the `.pre-vN` copy and no downgrade; service commands (`status`, `check`, `install`, `uninstall`); where files and logs live; troubleshooting: service unreachable (exit code 4), Not Paired, the notifier, an older binary on PATH exiting 2 and blocking prompts, a database refused for a newer schema, never copying the database while a `-wal` file is beside it; releasing (from README's Releases). Test: each command exists in `crates/agent-office/src/cli/`.
- [x] 3.3 `docs/development.md`: repo layout; prerequisites; build order (web before cargo) and the notifier build; design system and app icon (README's "Design and the App Icon"); every test command (`cargo test`, `pnpm --dir web typecheck`, `test`, `e2e`, `design:lint`, `sh scripts/release/test.sh`, `sh scripts/docs/test.sh`, `sh scripts/docs/check-links.sh`); conventions (OpenSpec changes, roadmap, `AGENTS.md`). Test: each command matches `web/package.json` scripts or an existing script.
- [x] 3.4 `README.md`: TL;DR, what it is, one-line status pointing at the roadmap, install from a release (D1); the "Going Back" sections deleted (D4); no docs map yet (task 4.1). Test: every section of `main`'s README has a home in 3.1–3.3, or is the rollback SQL.
- [x] 3.5 Tests that read the README (D11): `crates/ao-core/tests/db.rs` renames `readme_rollback_restores_v{3,4,5}_schema` to `rollback_v{4,5,6}_fixture_restores_v{3,4,5}_schema` and drops the README comparison; `crates/agent-office/tests/plugin_files.rs` renames `readme_gives_user_scope_install` to `operations_gives_user_scope_install`, reading `docs/operations.md` with the same phrases and the same negative check. Test: `cargo test -p ao-core --test db` and `cargo test -p agent-office --test plugin_files` pass.
- [x] 3.6 Group gate: `cargo test` passes; `sh scripts/docs/check-links.sh` reports no broken link in the files group 3 wrote.

## 4. Agent Instructions, Cross-Links and Design-Spec Removal (Tier T1; after groups 2 and 3)

- [ ] 4.1 `AGENTS.md`: all of `CLAUDE.md`'s rules; the clean-room rule's sources changed per D5 with its force unchanged; a docs map with where moved content now goes (D10); the docs-upkeep rule (D8); the migration-number rule (D6). `CLAUDE.md`: the single line `@AGENTS.md` (D7). `README.md`: the docs map. Cross-links between the guide, operations, development and architecture docs. Test: every rule in `main`'s `CLAUDE.md` appears in `AGENTS.md`.
- [ ] 4.2 Delete `docs/specs/`. `docs/roadmap.md`: remove its link to the spec. `openspec/config.yaml`: "follow AGENTS.md" (M7), and sources `docs/architecture/` and `openspec/specs/`. `openspec/changes/switch-over-trial/proposal.md`: its spec link becomes the GitHub permalink at `503d8ee`. Test: `git grep -n "docs/specs" -- ':!openspec/changes/archive' ':!openspec/changes/restructure-docs'` finds only that permalink, `scripts/release/test.sh` (a path-filter fixture) and the plain-text mention in `docs/reference/it-ux.md`.
- [ ] 4.3 `DESIGN.md`: top heading "Agent Office Visual Design System" (D9). Test: `pnpm --dir web design:lint` and `pnpm --dir web test` pass.
- [ ] 4.4 Group gate: `sh scripts/docs/check-links.sh` reports nothing; `openspec validate --all --strict` passes.

## 5. Roadmap, Decisions Index and Reference Touch-Ups (Tier T0)

- [ ] 5.1 `docs/roadmap.md` (D1): TL;DR; a table of in-progress and planned work with short status; a Direction section with the owner's open-ended-pages direction (12/6/2026) and the long-range items from the design spec (D5); a Done list linking every archived change in `openspec/changes/archive/`; the done slice plans removed. Test: every archive folder is linked exactly once.
- [ ] 5.2 `docs/decisions/README.md` (D3): index of decision 0001 and each archived change's D-numbered decisions (change, number, title, link), found with `grep -nE '^(### D[0-9]+|- \*\*D[0-9]+)' openspec/changes/archive/*/design.md`; it notes that `add-wake-spike` has no D-numbered decisions and `fix-notifier-icon-registration` has no `design.md`. Test: every match of that grep is listed.
- [ ] 5.3 `docs/reference/it-browser-and-security.md`, `docs/reference/it-service-cli-and-agents.md`: a TL;DR each. `docs/reference/it-ux.md`: the gap table dated as a 12/4/2026 snapshot. `openspec/specs/browser-ui/spec.md`: Purpose counts eight page types. Test: `openspec validate --all --strict` passes.
- [ ] 5.4 Group gate: `sh scripts/docs/check-links.sh` reports nothing.

## 6. Acceptance (Tier T1)

- [ ] 6.1 Run `sh scripts/docs/test.sh`, `sh scripts/docs/check-links.sh`, `cargo test`, `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web design:lint`, `openspec validate --all --strict`, and `git diff origin/main --name-only | xargs grep -nE '/Users/|C:\\\\Users'` (no hits). Record results and the commit here.

## Workflow Follow-Up

- Branch review (step 6), then `openspec archive restructure-docs --yes --skip-specs` on the branch.
- Propose follow-up changes: named migrations (D6), tests in CI before publishing, pruning `sessions` and `deleted_pages`, third-party notices, "design Dn" comments, the `scripts/docs/` release path filter.
