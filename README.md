# Agent Office

## What It Is

Agent Office is a personal, local tool: a small service that runs on your Mac, a command-line tool agents call, a browser UI where you answer, and plugins for Claude Code and Codex that hand your answers back to the session that asked, even hours later. Agents publish pages: options to pick from, changes to approve, plans, drafts to review before they are posted, checks that fill in as they run, a shared work board, reports and mixed block pages. Pages that need you wait in Waiting on You, and a macOS notification tells you when one starts waiting.

Status: see the [roadmap](docs/roadmap.md).

## Install From a Release

Download a release from the [releases page](https://github.com/jedibatman/agent-office/releases) with `curl` or `gh release download` (no login needed), check it, unpack it and run the `agent-office service install` inside its `Agent Office.app`, which installs the app in `~/Applications`; register the plugin once in Claude Code, in Codex or in both; then run `agent-office open` to pair your browser. Remove it with `agent-office service uninstall`, not the Trash. The steps are in [operations.md](docs/operations.md#install-from-a-release), with the plugins for [Claude Code](docs/operations.md#install-the-claude-code-plugin) and [Codex](docs/operations.md#install-the-codex-plugins). Codex's are added by hand, with four commands and your approval of their hooks. Reopening a closed session and the button that opens a page's session work only for Claude Code so far.

## Docs

| Doc | What It Covers |
|---|---|
| [Guide](docs/guide.md) | Using it: the page list, page types, answering, notifications, unattended reopen |
| [Operations](docs/operations.md) | Install, the plugins, upgrade, back up, service commands, files and logs, troubleshooting, releasing |
| [Development](docs/development.md) | Building from source, repo layout, tests, conventions |
| [Architecture](docs/architecture/) | How it works inside: the concepts in neutral terms, how Claude Code, Codex and macOS fill each role, then components, runtime, storage, flows, security, Known Gaps |
| [Roadmap](docs/roadmap.md) | Status of every change, and where it is heading |
| [Decisions](docs/decisions/) | Recorded decisions and an index of each change's numbered decisions |
| [Specs](openspec/specs/) | Requirements in force, by capability |
| [DESIGN.md](DESIGN.md) | The visual design system |
| [AGENTS.md](AGENTS.md) | Rules for agents working in this repo, and the full docs map |
| [SECURITY.md](SECURITY.md) | Reporting a security problem privately |

## Licence

MIT; see [LICENSE](LICENSE). The release binary also carries third-party code, listed with its licences in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
