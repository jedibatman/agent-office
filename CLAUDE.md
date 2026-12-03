# Agent Office: Agent Instructions

## Clean-Room Rule (Hard)
- Build only from the design in `docs/specs/`, the plain-language references in `docs/reference/`, public specifications, and the owner's own it-pages skill.
- Never open, search, or quote the source code of It (itcan.do), including any local checkout of it, its binary, or its repository on GitHub. If a question can only be answered from It's code, stop and ask the owner.
- Never copy It's code, names, or wording. The references describe behaviour; implement it in your own way.

## Conventions
- Service and CLI: Rust. Browser UI: TypeScript. Claude Code integration: a plugin (hooks plus a skill).
- Plans are OpenSpec changes in `openspec/changes/`, kept current as work lands. `docs/roadmap.md` maps milestones to changes; `docs/specs/` holds the approved design.
- Deliver changes with the `personal-dev-workflow` skill.
- No absolute local paths (`/Users/...`) in commits, docs, or code comments.
- Do not sign commits or tags.
