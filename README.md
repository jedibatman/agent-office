# Agent Office

## TL;DR

A personal, local tool for macOS where coding agents put decisions in front of you as pages in your browser, and your answers flow back to the session that asked, even hours later. Install it from a GitHub release, run `agent-office service install`, then `agent-office open`.

## What It Is

Agent Office is a small service that runs on your Mac, a command-line tool agents call, a browser UI where you answer, and a Claude Code plugin that hands your answers back to the session that asked. Agents publish pages: options to pick from, changes to approve, plans, drafts to review before they are posted, checks that fill in as they run, a shared work board, reports and mixed block pages. Pages that need you wait in Waiting on You, and a macOS notification tells you when one starts waiting.

Status: prereleases only, no stable release yet; what is done, in progress and planned is in the [roadmap](docs/roadmap.md).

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

## More

Using the page list, answering pages, notifications and unattended reopen are in the [guide](docs/guide.md). Upgrading, backups, service commands, file locations, troubleshooting and releasing are in [operations](docs/operations.md). Building from source, tests and conventions are in [development](docs/development.md). Specs in force are in [openspec/specs/](openspec/specs/), and plain-language notes on how It, the tool Agent Office replaces, behaves are in [docs/reference/](docs/reference/).
