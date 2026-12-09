# Agent Office

## TL;DR

A personal, local tool for macOS where coding agents put decisions in front of you as pages in your browser, and your answers flow back to the session that asked, even hours later. Install it from a GitHub release, run the release's `service install`, register the plugin once, then `agent-office open`.

## What It Is

Agent Office is a small service that runs on your Mac, a command-line tool agents call, a browser UI where you answer, and a Claude Code plugin that hands your answers back to the session that asked. Agents publish pages: options to pick from, changes to approve, plans, drafts to review before they are posted, checks that fill in as they run, a shared work board, reports and mixed block pages. Pages that need you wait in Waiting on You, and a macOS notification tells you when one starts waiting.

Status: see the [roadmap](docs/roadmap.md).

## Install From a Release

Download a release with `gh`, check it, unpack it and run its `agent-office service install`; register the Claude Code plugin once; then run `agent-office open` to pair your browser. The steps are in [operations.md](docs/operations.md#install-from-a-release).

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
