# Design: Restructure the Docs and Add Architecture Docs

## Context

See proposal.md for why. Two read-only subagent passes on 12/9/2026 at `503d8ee` ground this plan: a docs audit (15 findings, no dead links) and an architecture map traced from code (components, topology, storage, flows, domain model, security, decisions made only in code). Implementers work from the code itself, not from those reports; the reports only say where to look.

## Goals / Non-Goals

**Goals:**
- A contributor can learn the system's shape, its main flows and where each lives in code from `docs/architecture/` alone.
- Every topic has one home; status lives only in the roadmap.
- Docs are kept current by rule, and moved files are caught by a link check.

**Non-Goals:**
- Changing code, schema, API, plugin or the skill.
- Restating OpenSpec requirements; the architecture docs link to `openspec/specs/`.
- Editing archived changes, or the active `add-self-update` and `switch-over-trial` changes beyond one link.
- Fixing the code gaps the architecture map found (D6, follow-ups).

## Decisions

All decided by the owner on 12/9/2026 on the decisions page (two rounds).

### D1. Full Restructure

README becomes an entry point (TL;DR, what it is, one-line status pointing at the roadmap, install from a release, a docs map). Its content moves to `docs/guide.md` (owner using the tool), `docs/operations.md` (install, upgrade, plugin install, back up, files and logs, service commands, troubleshooting, releasing) and `docs/development.md` (repo layout, prerequisites, build, every test command, conventions). Alternative rejected: add architecture and development docs but leave README and roadmap shapes as they are.

### D2. Architecture as a Folder With an Overview

`docs/architecture/README.md` (TL;DR, Purpose and Scope, component map, runtime topology diagram, domain model and glossary, design choices as built, Known Gaps, links), plus `runtime.md`, `storage.md`, `flows.md` and `security.md`. Alternative rejected: one long `docs/architecture.md`.

### D3. Describe As-Built, Plus a Decisions Index

Decisions made only in code are described as what the code does, under Design Choices in the overview, and the ones that look like accidents go under Known Gaps. `docs/decisions/README.md` indexes decision 0001 and each archived change's D-numbered decisions. No retroactive ADRs, so no default is recorded as a decision the owner made. Alternative rejected: backfill ADRs 0002+.

### D4. Delete the Rollback SQL

The README's three "Going Back" sections go. `docs/operations.md` says: back up before an upgrade that may move the schema; a migration that rebuilds a table keeps a `.pre-vN` copy; there is no supported downgrade (fail forward). The fixtures in `crates/ao-core/tests/fixtures/` keep the SQL. Alternative rejected: move the steps to operations as history.

### D5. Remove the Design Spec, Carry Its Purpose Over

Delete `docs/specs/` (owner: "this is what git history is for"). The overview's Purpose and Scope carries what is still true from it: why agent-office exists (licence, name, weight, narrow use; It's behaviour stated briefly with a link to `docs/reference/`), the goals the code meets, the non-goals and anti-goals still in force (self-update is no longer a non-goal), the approaches considered (why one Rust service), the performance targets, and "a page lives in exactly one tool". The port range the service refuses (4700–4741) and why goes in `runtime.md`. The long-range items (agent-written pages, phone access, other agent apps, an MCP adapter) go in the roadmap's Direction section. The clean-room rule and `openspec/config.yaml` name `docs/architecture/` and `openspec/specs/` as build sources in its place. The `switch-over-trial` proposal's link points at the file on GitHub at `503d8ee`. Alternative rejected: remove only, losing the "why".

### D6. Counted Schema Version Is a Known Gap; Fix in a Follow-Up

The schema version is the number of migrations (`PRAGMA user_version`), so two branches that each add a migration claim the same number; `add-self-update` already collides with block pages on 6. The owner flagged this as a problem for concurrent work. This change documents it in `storage.md` and Known Gaps, and `AGENTS.md` tells a branch that adds a migration to recheck its number against `main` before merging. A separate OpenSpec change will replace the counted version with named migrations recorded in a table. Alternative rejected: fix it in this docs change.

### D7. AGENTS.md Is the Source; CLAUDE.md Imports It

`AGENTS.md` holds every agent instruction now in `CLAUDE.md`, plus a docs map and the rules from D6 and D8. `CLAUDE.md` is the single line `@AGENTS.md`, which Claude Code expands on load. Alternative rejected: `CLAUDE.md` as a symlink.

### D8. Docs-Upkeep Rule Plus a Link Check

Rule in `AGENTS.md`: a change that alters what a doc describes (behaviour, a command, a file location, a flow, a decision) updates that doc in the same PR, and the Known Gaps list is updated when a gap is closed or found. `scripts/docs/check-links.sh` checks every relative link in the living docs and is listed in `docs/development.md`. Alternative rejected: rule only.

### D9. Defaults Stated on the Decisions Page

Defaults, not choices between options, so no alternative was weighed. Taken as stated in round 1's summary, with no objection: `DESIGN.md` stays at the root (its format and `design:lint` expect it) and its top heading becomes "Agent Office Visual Design System"; `docs/reference/` content stays apart from TL;DRs on two files and a date on the `it-ux` gap table.

### D10. In-Flight Changes Keep Their Text; AGENTS.md Maps the Moves

`add-self-update` plans a README "Updates" section and points recovery at the README; `switch-over-trial` edits the roadmap's M5 section. Both stay unedited (apart from D5's link). `AGENTS.md`'s docs map says where such content now goes: user-facing install, update and recovery text in `docs/operations.md`; milestone status in the roadmap's table row. Plan-review finding M8, 12/9/2026.

### D11. Doc Tests That Read the README Follow the Content

Two moves break tests that read `README.md`: D4 removes the rollback SQL that `readme_rollback_restores_v{3,4,5}_schema` compare with their fixtures, and D1's single plugin install path moves the commands `readme_gives_user_scope_install` asserts. The rollback tests keep running their fixtures (D4 keeps the SQL) without the README comparison, renamed `rollback_v{4,5,6}_fixture_restores_v{3,4,5}_schema`; the plugin test reads `docs/operations.md` and is renamed `operations_gives_user_scope_install`. Test files only; no product code changes. Plan-review finding M1, 12/9/2026.

## Global Constraints

- **Clean room (hard):** never open, search or quote It's source, binary or repository. Facts come from this repo's code. `docs/reference/` stays the only place It's behaviour is described.
- **Accuracy:** every fact about the system is checked against code at the branch's base and names its source file (repo-relative path, plus a function or type name where useful). No line numbers: they rot.
- **Values to use** (from code at `503d8ee`; implementers re-read them): browser port `127.0.0.1:4790`, overridable by `AGENT_OFFICE_PORT`; LaunchAgent label `local.agent-office`; home `$AGENT_OFFICE_HOME` or `~/Library/Application Support/agent-office`; logs under `~/Library/Logs/agent-office/`; schema version 6, migrations `0001`–`0006`; eight page types; Server-Sent Events, not WebSocket; socket token in a 0600 file, new on every start.
- **Style:** Title Case headings; a TL;DR at the top of every new or rewritten doc; plain, short sentences; tables only for real structure. No absolute local paths (home-relative `~/` paths for documented file locations are fine).
- **Diagrams:** Mermaid code fences (GitHub renders them). Each diagram has a sentence before it saying what it shows.
- **Link check scope:** `README.md`, `AGENTS.md`, `CLAUDE.md`, `DESIGN.md`, `docs/**/*.md`, `openspec/specs/**/*.md`. Not `openspec/changes/` (history and in-flight plans). It checks inline links and images (`[text](target)`, `![alt](target)`) and reference definitions (`[label]: target`) whose target is a relative file or folder. It skips text inside code spans and fenced blocks, any target with a URL scheme (`http:`, `mailto:`, `javascript:` …), and same-file `#anchors`; an anchor on a file link is stripped before the check. Anchors themselves are not checked.
- **Script style:** POSIX `sh`, like `scripts/release/`; the test script prints PASS or FAIL per test and exits 1 on any failure.

## Interfaces

- **Group 1 produces** `sh scripts/docs/check-links.sh [root]`: prints each broken link as `<file>: <target>`, exits 0 when none, 1 when any. Consumed by groups 2–6 as their link gate.
- **Group 2 produces** `docs/architecture/{README,runtime,storage,flows,security}.md`, with a `## Purpose and Scope` and a `## Known Gaps` section in `README.md`. Its links go only to its own pages, `openspec/specs/`, `docs/reference/`, `docs/decisions/0001-wake-idle-session.md` (exists; no group moves it) and source files. Consumed by group 4 (clean-room sources, docs map) and group 5 (decisions index links).
- **Group 3 produces** `docs/guide.md`, `docs/operations.md`, `docs/development.md` and the slim `README.md` without its docs map. Its links go only to its own files, `openspec/specs/`, `docs/roadmap.md`, `docs/reference/`, `DESIGN.md` and source files; `AGENTS.md` is named in backticks. Consumed by group 4.
- **Group 4 adds the cross-links:** the README docs map and links between the guide, operations, development and architecture docs, once all exist.
- **Groups 2 and 3** have disjoint write sets and no links into each other's files, so they can run in parallel.

## Review Focus

- Facts in the architecture docs against the code: values, flows, file names, the answer lifecycle, the security guards.
- Nothing lost from the README that is still true and useful (every removed section has a new home or is the rollback SQL).
- The clean-room rule keeps its force after its sources change.
- Diagrams render and match the prose.

## Assumptions

- Claude Code expands an `@AGENTS.md` line in `CLAUDE.md` (its documented import syntax).
- The GitHub permalink to the deleted design spec is acceptable in the `switch-over-trial` proposal (the repo is private; the owner can read it).
- Mermaid diagrams are checked by rendering each one in a scratch page in the app's built-in browser, with Mermaid's script from the jsDelivr CDN (owner's pick on the plan page, 12/9/2026, which also approved the plan).

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 (12/9/2026) | Fresh plan reviewer (Plan agent) | 9: cargo tests read the README (M1); task 4.2's grep and a roadmap link to the spec (M2); link check scope would flag `javascript:` in inline code (M3); groups 2 and 3 link into later groups' files (M4); decisions index misses `- **Dn` bullets (M5); design-spec content without a home (M6); `config.yaml` points at CLAUDE.md (M7); in-flight changes target moved sections (M8); README build and troubleshooting content without a home (M9). Minors: refresh-after-merge wording, plugin path and roadmap shape lacked a D, README Use intro, Mermaid method, missing gates for groups 3–5, D9 alternative, `scripts/docs` path filter. | D5 widened; D10, D11 added; link check scope and Interfaces rewritten; tasks 1.1, 2.1, 3.2–3.6, 4.1–4.4, 5.1–5.2 and gates 3.6, 4.4, 5.4 revised or added; Mermaid method moved to the plan page; release path filter listed as a follow-up. |
| 2 (12/9/2026) | Same reviewer, confirmation pass | None. One minor: group 3's allowed link targets missed the roadmap and references. | Allowed targets widened. No further material findings. |
| Branch review (12/9/2026) | Lane 1 facts and fidelity; lane 2 docs quality (T1) | Lane 1: two requirements in force still named the README (claude-code-plugin "User-Scope Install", service-lifecycle "Going Back Before Block Pages"), so `skip_specs` was wrong (M1); archiving would break the roadmap link and the Done and decisions-index invariants (M2). Lane 2: setup path skipped plugin registration (F1); no rule updates the roadmap and decisions index on archive (F2). | Spec deltas added (REMOVED plus ADDED for both requirements; `skip_specs` dropped; archive without `--skip-specs`); archive-commit steps added to Workflow Follow-Up and an archive rule to `AGENTS.md`; docs fixes per both lanes, including a shorter decisions index (task 5.2's test changes to one entry per change). |
