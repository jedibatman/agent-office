# Agent Office: Agent Instructions

## Clean-Room Rule (Hard)
- Build only from the system as described in [`docs/architecture/`](docs/architecture/) and the requirements in [`openspec/specs/`](openspec/specs/), the plain-language references in [`docs/reference/`](docs/reference/), public specifications, and the owner's own it-pages skill.
- Never open, search, or quote the source code of It (itcan.do), including any local checkout of it, its binary, or its repository on GitHub. If a question can only be answered from It's code, stop and ask the owner.
- Never copy It's code, names, or wording. The references describe behaviour; implement it in your own way.
- Observing It's running UI as a user is allowed (owner ruling, 12/4/2026): its screens, flows, public site, tour, and the `it` command's help and tour text. The observer writes what it saw, in its own words, into `docs/reference/it-ux.md`; it copies no labels, wording or visual assets and commits no screenshots. Builders learn It's UI only from that reference, never from It itself. The observer doesn't answer, change or delete the owner's real It pages, settings, displays or machines.

## Conventions
- Service and CLI: Rust. Browser UI: TypeScript. Claude Code integration: a plugin (hooks plus a skill).
- Plans are OpenSpec changes in `openspec/changes/`, kept current as work lands. [`docs/roadmap.md`](docs/roadmap.md) maps milestones to changes and is the one place status lives. [`docs/architecture/`](docs/architecture/) describes the system as built; [`openspec/specs/`](openspec/specs/) holds the requirements in force.
- Deliver changes with the `personal-dev-workflow` skill.
- No absolute local paths (`/Users/...`) in commits, docs, or code comments.
- Do not sign commits or tags.

## Keeping Docs Current
- A change that alters what a doc describes (behaviour, a command, a file location, a flow, a decision) updates that doc in the same PR.
- Architecture docs are concepts first, bindings second:
  - A change to a role, a contract between roles, or a rule that holds everywhere updates [`docs/architecture/concepts.md`](docs/architecture/concepts.md).
  - A change to what an agent host or a platform must provide updates that component contract ([`bindings/agent-host/README.md`](docs/architecture/bindings/agent-host/README.md) or [`bindings/platform/README.md`](docs/architecture/bindings/platform/README.md)), and a new binding is added to its Bindings list.
  - A change to how a binding meets a capability (today Claude Code or macOS) updates that binding page ([`claude-code.md`](docs/architecture/bindings/agent-host/claude-code.md) or [`macos.md`](docs/architecture/bindings/platform/macos.md)), including its boundary status.
  - The context diagram appears in both [`concepts.md`](docs/architecture/concepts.md) and the [overview](docs/architecture/README.md); a change to one updates both.
- Update the Known Gaps list in [`docs/architecture/README.md`](docs/architecture/README.md#known-gaps) when a gap is closed or found.
- When a change is archived, move its roadmap row to Done (linking the archive folder) and update the roadmap summary, add its D-numbered decisions to [`docs/decisions/README.md`](docs/decisions/README.md), and run `sh scripts/docs/check-links.sh`.
- Run `sh scripts/docs/check-links.sh` after moving or renaming a doc; it lists every broken relative link in the living docs.

## Migration Numbers
The schema version is the count of migrations, so two branches that each add one claim the same number ([storage.md](docs/architecture/storage.md#schema-version-and-the-concurrent-branch-hazard)). Until named migrations replace the count, a branch that adds a migration rechecks its number against `origin/main` before merging, and renumbers if `main` has taken it.

## Docs Map

| Where | What Lives There |
|---|---|
| [`README.md`](README.md) | Entry point: what it is, install from a release, this map in short |
| [`docs/guide.md`](docs/guide.md) | Using it: pairing, the page list, page types, answering, notifications, unattended reopen |
| [`docs/operations.md`](docs/operations.md) | Install, plugin install, upgrade, back up, service commands, files and logs, troubleshooting, releasing |
| [`docs/development.md`](docs/development.md) | Repo layout, prerequisites, build, every test command, conventions |
| [`docs/architecture/`](docs/architecture/) | The architecture, concepts first: [`concepts.md`](docs/architecture/concepts.md) (roles, contracts, rules in neutral terms), `bindings/` (each component's contract and how Claude Code and macOS meet it), then the as-built pages: components, runtime, storage, flows, security, design choices, Known Gaps |
| [`docs/roadmap.md`](docs/roadmap.md) | Status of every change, planned work and the long-range direction |
| [`docs/decisions/`](docs/decisions/) | Decision records and the index of each change's numbered decisions |
| [`docs/reference/`](docs/reference/) | Plain-language descriptions of how It behaves (the only place It is described) |
| [`DESIGN.md`](DESIGN.md) | The visual design system |
| [`openspec/specs/`](openspec/specs/) | Requirements in force, by capability |
| `openspec/changes/` | Active changes; finished ones in `archive/` |

Older plans, including the active `add-self-update` and `switch-over-trial` changes, name places that have moved. Put such content here instead:

- User-facing install, update and recovery text (once in the README): [`docs/operations.md`](docs/operations.md).
- Milestone status (once in roadmap milestone sections): that milestone's row in the [roadmap](docs/roadmap.md) table.
- Status lines: the roadmap only; the README keeps a pointer to it.
- The approved design of 12/3/2026, now deleted (git history keeps it): what is still true is in [`docs/architecture/README.md`](docs/architecture/README.md) (purpose and scope) and the roadmap's Direction section.
