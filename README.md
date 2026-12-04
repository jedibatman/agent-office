# Agent Office

A personal, local tool where coding agents put decisions in front of you as pages in your browser, and your answers flow back to the session that asked, even hours later.

Status: M1 (core service) done; its specs are in [openspec/specs/](openspec/specs/). See the [roadmap](docs/roadmap.md).

- Design: [docs/specs/2026-12-03-agent-office-design.md](docs/specs/2026-12-03-agent-office-design.md)
- Reference (how It works, in plain language): [docs/reference/](docs/reference/)
- Plans: OpenSpec changes in [openspec/changes/](openspec/changes/), mapped to milestones in [docs/roadmap.md](docs/roadmap.md)

## Install the Claude Code Plugin (Test Folder)

Until M5, install the plugin only at project scope, in one test folder outside this repo. The plugin's hooks run `agent-office hook <event>`, so the `agent-office` CLI must be on your `PATH` (`agent-office service install` links it into `~/.local/bin`).

Run these in the test folder:

```bash
claude plugin marketplace add <path to this repo> --scope project
claude plugin install agent-office@agent-office --scope project
```

Sessions that are already open need `/reload-plugins`. M5 installs the plugin user-wide.
