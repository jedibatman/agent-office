# Proposal: Add Release Builds

## Why

Every install of agent-office today rebuilds from the git checkout: the web UI, the Rust binary and the Swift notifier, then `service install`. The plugin installs from the main checkout and stays at version 0.1.0, so `claude plugin update` often keeps the old copy. There is no CI, no release and no version a person or a program can compare.

The owner wants to install and update from official GitHub releases instead, and, as the next step ([`add-self-update`](../../add-self-update/)), have the installed app notice and install updates itself (owner, 12/6/2026). This change is the first half of milestone M6: it makes the releases.

## What Changes

- **Versions from git.** GitVersion works out a semver version from tags and history. A merge to `main` is a prerelease `X.Y.Z-pre.N` (the newest merge of a burst: a run still waiting is replaced by a newer push); the owner pushes a `vX.Y.Z` tag by hand for a stable release. The build stamps the version into the binary and the plugin; nothing commits version bumps. A build from source without a stamped version is a dev build, `0.0.0-dev+<sha>`.
- **A release workflow.** `.github/workflows/release.yml` builds on an Apple Silicon GitHub runner: the web UI, the binary, the notifier app, both signed with one self-signed code-signing certificate. It smoke-tests the result, packs `bin/agent-office` and `notifier/AgentOfficeNotifier.app` into a tarball with a checksum, and publishes a GitHub release (marked prerelease for `-pre` versions). Old prereleases beyond the newest 20 are deleted.
- **The plugin travels inside the binary.** `service install` writes the plugin and a one-plugin marketplace into the service home, with the plugin's version set to the binary's version, and, whenever `claude` is on the `PATH`, asks Claude Code to refresh from wherever the user-scope `agent-office` marketplace is registered (it picks up the new plugin once the marketplace is moved to `<home>/claude-plugin`).
- **Version and health on the CLI.** `agent-office --version`; `/ping` and `service status` report the version; a new `agent-office service check --home <dir>` opens a database, applies migrations and checks its integrity without starting the service (the release smoke test now, the updater's preflight in `add-self-update`).
- **Install from a release.** README steps: `gh release download`, unpack, `bin/agent-office service install`.
- **Design amendment.** The approved design lists self-update as a non-goal of the first version; M6 lifts that (owner, 12/6/2026).

## Capabilities

### New Capabilities

- `release-delivery`: how a version is worked out, what a release holds, how it is signed and published, and how it is installed.

### Modified Capabilities

- `cli`: `--version`, the version in `service status`, and `service check`.
- `claude-code-plugin`: the plugin is installed from the service home at the binary's version.

## Impact

- **New files:** `GitVersion.yml`, `.github/workflows/release.yml`, `macos/signing/` (public certificate and its code requirement), `crates/agent-office/src/version.rs`, `crates/agent-office/src/plugin_install.rs`.
- **Changed:** `crates/agent-office/build.rs`, `main.rs`, `cli/service.rs`, `launchd.rs`, `service/agent_api.rs`, `macos/notifier/build.sh`, `README.md`, `docs/roadmap.md`, the approved design's non-goals.
- **Outside the repo (each with the owner's yes):** a self-signed certificate made once, its private key stored as two Actions secrets; the first workflow run publishes the first prerelease; the owner's machine moves to a release build and the plugin marketplace moves from the checkout to the service home.
- **CI minutes:** macOS runner minutes count against the private repo's allowance at a multiple of Linux minutes. Docs-only merges skip the build; caches cut the rest.
- **Ordering:** before `add-self-update`, which needs the version, the signing requirement, `service check` and the plugin layout. Independent of `switch-over-trial`, but the machine steps wait for a moment with no open page waiting.
