# Proposal: Concept-First Architecture Docs

## Why

The architecture docs in `docs/architecture/` explain the system only through today's agent host (Claude Code) and platform (macOS): hook names, launchd, a Unix socket, `~/Library`, `osascript`. Someone who doesn't know those tools can't tell which parts are essential to Agent Office and which belong to the binding. They can't tell what a second agent host or operating system would have to provide either. The owner wants the architecture told in neutral terms first and in specific terms second, so that it carries forward to other hosts and operating systems later, without committing to build them. The owner also wants the `## TL;DR` heading gone from every living doc.

## What Changes

- New `docs/architecture/concepts.md`, written without naming any host, OS, language or library. It covers:
  - the roles and the contracts between them
  - the rules that hold in every binding
  - the main flows in neutral terms
  - a glossary
  - two neutral diagrams
- New component folders under `docs/architecture/bindings/`: `agent-host/` and `platform/`. Each opens with a neutral `README.md` that holds that component's contract, meaning what any agent host or any platform must provide. Then come today's binding pages: `agent-host/claude-code.md` and `platform/macos.md`, one row per capability. Each row says how today's binding meets the role, where in the code, whether the code has a real boundary there (explicit, test seam only, or tangled), and any limits.
- `docs/architecture/README.md` changes:
  - a reading order: concepts, then bindings, then the as-built pages
  - the neutral context diagram first, then the as-built topology
  - a design choice recording that the code isn't split along these seams, on purpose
- `runtime.md`, `storage.md`, `flows.md` and `security.md` each open with a neutral paragraph. Where a page mixes concept and binding, the binding-only detail moves under a "Today's Binding" subheading. Section anchors that other docs link to stay the same.
- The `## TL;DR` heading is removed from all 17 living docs. A short summary paragraph, with no heading, opens the roadmap, the architecture overview, the concepts page, the guide and operations. The rest start straight in. Archived changes are left as they are.
- `AGENTS.md` and `openspec/config.yaml` get an upkeep rule:
  - A change to a role or contract updates `concepts.md`.
  - A change to how a binding meets a role updates that binding page.
  - The docs map lists the new pages.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. Docs only (`skip_specs: true`). The platform-specific requirements correctly describe today's binding, and no requirement links into `docs/architecture/`.

## Impact

- Docs only: `docs/architecture/**`, the 17 living docs that have a TL;DR, `AGENTS.md`, `openspec/config.yaml`, `docs/roadmap.md` and `docs/decisions/README.md`.
- No code, schema, API, plugin or skill changes. Merging starts no prerelease build, because `.github/workflows/release.yml` ignores `**/*.md`, `docs/**` and `openspec/**`.
- Follow-up, not in this change: making the agent-host seam explicit in code. Claude's hook names currently sit in core session code, the database requires `config_dir`, and reopen is fixed to `claude --resume`.
