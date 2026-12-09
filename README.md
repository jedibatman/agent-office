# Agent Office

## TL;DR

A personal, local tool for macOS where coding agents put decisions in front of you as pages in your browser, and your answers flow back to the session that asked, even hours later. Install it from a GitHub release, run the release's `service install`, then `agent-office open`.

## What It Is

Agent Office is a small service that runs on your Mac, a command-line tool agents call, a browser UI where you answer, and a Claude Code plugin that hands your answers back to the session that asked. Agents publish pages: options to pick from, changes to approve, plans, drafts to review before they are posted, checks that fill in as they run, a shared work board, reports and mixed block pages. Pages that need you wait in Waiting on You, and a macOS notification tells you when one starts waiting.

Status: see the [roadmap](docs/roadmap.md).

## Install From a Release

The repo is private, so downloads go through your `gh` login. Find a version with `gh release list --repo jedibatman/agent-office`, then download it, check it and unpack it into a fresh folder. The example version is `0.1.0-pre.3`: put yours in the file names.

```bash
gh release download v0.1.0-pre.3 --repo jedibatman/agent-office --pattern 'agent-office-0.1.0-pre.3-aarch64-apple-darwin.tar.gz*' --dir <folder>
```

```bash
cd <folder> && shasum -a 256 -c agent-office-0.1.0-pre.3-aarch64-apple-darwin.tar.gz.sha256 && tar -xzf agent-office-0.1.0-pre.3-aarch64-apple-darwin.tar.gz
```

```bash
<folder>/agent-office-<version>/bin/agent-office service install
agent-office open
```

`service install` installs the binary, the notifier and the Claude Code plugin, and starts the service. `agent-office open` pairs your browser. Register the plugin with Claude Code once, as in [operations.md](docs/operations.md#install-the-claude-code-plugin).

## Docs

| Doc | What It Covers |
|---|---|
| [Guide](docs/guide.md) | Using it: the page list, page types, answering, notifications, unattended reopen |
| [Operations](docs/operations.md) | Install, the plugin, upgrade, back up, service commands, files and logs, troubleshooting, releasing |
| [Development](docs/development.md) | Building from source, repo layout, tests, conventions |
| [Architecture](docs/architecture/) | How it works inside: components, runtime, storage, flows, security, Known Gaps |
| [Roadmap](docs/roadmap.md) | Status of every change, and where it is heading |
| [Decisions](docs/decisions/) | Recorded decisions and an index of each change's numbered decisions |
| [Specs](openspec/specs/) | Requirements in force, by capability |
| [References](docs/reference/) | Plain-language notes on how It, the tool Agent Office replaces, behaves |
| [DESIGN.md](DESIGN.md) | The visual design system |
| [AGENTS.md](AGENTS.md) | Rules for agents working in this repo, and the full docs map |
