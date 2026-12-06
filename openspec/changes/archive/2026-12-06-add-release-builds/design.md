# Design: Add Release Builds

## Context

See `proposal.md` for why. Sources: the approved design (`docs/specs/2026-12-03-agent-office-design.md`), the main specs in `openspec/specs/cli/`, `openspec/specs/claude-code-plugin/` and `openspec/specs/service-lifecycle/`, the install code in `crates/agent-office/src/launchd.rs` and `cli/service.rs`, `macos/notifier/build.sh`, the README's install and plugin sections, and the owner's answers on the page `release-updates-direction` (D1). Nothing here comes from It.

**Shape of the change.** A version stamped at build time; a GitHub Actions workflow that builds, signs, smoke-tests and publishes; the plugin written by `service install` from inside the binary; three small CLI additions. No schema change and no browser change. The companion change [`add-self-update`](../../add-self-update/) builds the update checker and installer on top.

## Goals / Non-Goals

**Goals:**
- Merges to `main` publish prereleases (the newest merge of a burst: a run still waiting is replaced by a newer push), and a `vX.Y.Z` tag the owner pushes publishes a stable release, with no other step.
- A release is everything an install needs: the binary (web UI and plugin inside) and the notifier app, signed with one stable identity.
- Installing from a release uses the same `service install` as a source build.
- The plugin Claude Code runs always matches the binary on `PATH`.

**Non-Goals:**
- Checking for or installing updates (`add-self-update`).
- Intel or universal builds, a Homebrew tap, notarization or an Apple Developer ID (owner, 12/6/2026: later, if ever).
- Running the test suites in CI. Tests stay local, before merge, as today; CI runs a smoke test (D3).
- Changelogs beyond GitHub's generated release notes.

## Decisions

### D1. Owner Choices (12/6/2026)

Asked on the options page `release-updates-direction`, two rounds, answered 12/6/2026:

| Question | Pick | Owner's note |
|---|---|---|
| Overall approach | Own updater on GitHub Releases | |
| Where releases are downloaded from | Keep the repo private; use the owner's `gh` login | |
| What publishes a release | Other | "the first option and using semver... I am a huge fan of GitVersion" |
| Default update behaviour | Notify by default, Install Automatically as a setting | |
| Channel for this Mac | Prerelease | |
| Code signing | Self-signed certificate | |
| How the plugin moves with the binary | Carried inside the binary | |
| Homebrew and Intel Macs | Neither for now | |
| Versioning tool (round 2) | GitVersion | |
| How a bigger bump is asked for (round 2) | Other | "I have typically just gone with the approach of manually tagging and pushing a git tag when a release needs to be created.. anything else is automatic and a prerelease tag of some kind" |

This design's reading of the two Other answers: a merge to `main` is an automatic prerelease (the newest of a burst; see D3's concurrency); a stable release happens only when the owner pushes a `vX.Y.Z` tag by hand, and that tag sets the number. Prereleases count up from the last stable tag at the next patch (D2). `+semver:` messages still work (GitVersion reads them) but nothing relies on them. The plan page confirms this reading (Q1).

**Plan approval (12/6/2026).** The owner approved the M6 plan on the page `add-release-builds-plan` (version v1): Q1 prereleases count toward the next patch, as read above; Q2 keep the newest 20 prereleases; Q3 Other: "smoke test only, and then longer term we just move to public and open source this", read as the smoke test only (the recommended pick), with making the repo public and open source noted as a later direction (it would drop the `gh` token need, make Actions minutes free and make a Homebrew tap easy; not part of M6); Q7 the first version is 0.1.0. Approval covers implementing this change and archiving it on its branch once review is clean; every step outside the repo still gets its own yes.

**Amends the approved design.** Its non-goals list self-update for the first version. M6 lifts that; group 6 edits the design's non-goals line to say so, with the date.

### D2. Versions

- **`GitVersion.yml`** at the repo root, GitVersion 7 (its v7 configuration layout; the action pins `versionSpec: 7.0.x`):

  ```yaml
  calculation:
    branches:
      main:
        increment: Patch
        label: pre
        mode: ContinuousDelivery
    next-version: 0.1.0
    tag-prefix: "[vV]?"
  output: {}
  workflow: GitHubFlow/v1
  ```

  Checked 12/6/2026 (task 0.3) with the `gittools/gitversion` 7.0.1 image on scratch repos: three commits and no tag give `0.1.0-pre.3`; a `v0.1.0` tag on HEAD gives `0.1.0`; one and two commits after it give `0.1.1-pre.1` and `0.1.1-pre.2`; a workflow-style `v0.1.1-pre.2` tag on HEAD gives `0.1.1-pre.2`, and one and two commits after it give `0.1.1-pre.3` and `0.1.1-pre.4`, so the workflow's own tags never cause a repeat. `ContinuousDeployment` drops the label (`0.1.1` for every commit) and is wrong here. GitVersion 7 reads its config only in this layout (a v6 file is refused) and sends usage telemetry unless `DO_NOT_TRACK=1`, which the workflow sets.

- **Stamping.** `crates/agent-office/build.rs` reads `AGENT_OFFICE_VERSION`. When set, it must parse as semver (`semver` as a build dependency and a dev dependency) or the build fails; when unset, the version is `0.0.0-dev+<short sha>` from `git rev-parse --short HEAD`, or `0.0.0-dev` when git fails. It exports `AO_VERSION`; `crates/agent-office/src/version.rs` holds `pub const VERSION: &str = env!("AO_VERSION");`. `rerun-if-env-changed=AGENT_OFFICE_VERSION`. A dev build's sha can be stale after an incremental build; accepted (dev builds only).
- **Where it shows.** `agent-office --version` prints `agent-office <VERSION>`; `/ping` answers `{"ok": true, "version": VERSION}`; `service status` adds `version` from the ping when the service answered; the plugin's `plugin.json` carries it and the notifier's `Info.plist` carries it in `AgentOfficeVersion` (its `CFBundleShortVersionString` and `CFBundleVersion` hold only the `MAJOR.MINOR.PATCH` core, which macOS requires) (D5, D6). A dev build sorts below every release, so `add-self-update` always offers a release over it.

### D3. Release Workflow

`.github/workflows/release.yml`, one job on `macos-15` (Apple Silicon):

- **Triggers:** `push` to `main` with `paths: ['**', '!docs/**', '!openspec/**', '!**/*.md', 'plugin/**']` (later patterns win, so a change under `plugin/`, Markdown skill files included, still builds: the binary embeds them), and `push` of tags matching `v[0-9]+.[0-9]+.[0-9]+`. Tags the workflow itself creates (with `GITHUB_TOKEN`) start no run. `concurrency: { group: release-${{ github.ref }}, cancel-in-progress: false }` (one group per ref, so a queued tag run is never cancelled by a newer main run, which would leave the stable release unpublished). `permissions: { contents: write }`.
- **Version:** checkout with `fetch-depth: 0`; GitTools `gitversion/setup` and `gitversion/execute`; `VERSION` is its `SemVer` output. On a tag push, `VERSION` must equal the tag without its `v`, else the job fails. On a `main` push whose `VERSION` has no `-pre.` (the commit carries a stable tag, as after `git push --follow-tags`), the job ends successfully and leaves publishing to the tag's own run. If a release `v$VERSION` already exists: when the commit its tag points to (`git rev-list -n1 "v$VERSION"` after fetching tags; not the release's `target_commitish`, which is a branch name for `--verify-tag` releases) is `$GITHUB_SHA` (a re-run) the job ends successfully without publishing; otherwise the job fails, so a repeated version is never hidden.
- **Build:** Node 24 and pnpm (from `packageManager`); `pnpm --dir web install --frozen-lockfile && pnpm --dir web build`; `AGENT_OFFICE_VERSION=$VERSION cargo build --release --locked`; `CODESIGN_IDENTITY=… AGENT_OFFICE_VERSION=$VERSION macos/notifier/build.sh`. Rust and pnpm caches. Third-party actions pinned by commit SHA.
- **Sign (D4):** a temporary keychain made, unlocked and put on the search list (`security create-keychain -p "$KCPW" "$KC"`, `security set-keychain-settings -lut 3600 "$KC"`, `security unlock-keychain -p "$KCPW" "$KC"`, `security list-keychains -d user -s "$KC" $(security list-keychains -d user | tr -d '"')`), the `.p12` imported with `security import … -k "$KC" -P "$P12PW" -T /usr/bin/codesign`, then `security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$KCPW" "$KC"` so `codesign` never prompts; `codesign --force --sign "$IDENTITY" --keychain "$KC" --identifier local.agent-office --timestamp=none target/release/agent-office`; the notifier is signed by `build.sh` with the same identity. The keychain is deleted at the end (`if: always()`).
- **Smoke test:** `agent-office --version` prints `agent-office $VERSION`; `codesign --verify --strict -R="$(cat macos/signing/agent-office.req)"` passes on the binary and `-R="$(cat macos/signing/notifier.req)"` on the notifier; `agent-office service check --home "$(mktemp -d)"` exits 0 and reports the newest schema.
- **Pack:** with `COPYFILE_DISABLE=1` (no `._` metadata files), `agent-office-$VERSION/bin/agent-office` and `agent-office-$VERSION/notifier/AgentOfficeNotifier.app` in `agent-office-$VERSION-aarch64-apple-darwin.tar.gz`, plus `….tar.gz.sha256` in `shasum -a 256` format.
- **Publish:** `gh release create "v$VERSION" <assets> --title "Agent Office $VERSION" --generate-notes`, with `--target "$GITHUB_SHA" --prerelease` on `main` and `--verify-tag` on a tag.
- **Prune (planner's call, plan question Q2):** after publishing on `main`, delete prereleases older than the newest 20, with their tags (`gh release delete <tag> --cleanup-tag --yes`). Stable releases are never deleted.

### D4. Signing

- One self-signed code-signing certificate, CN `Agent Office Code Signing`, RSA 2048, 10 years, key usage `digitalSignature`, extended key usage `codeSigning`, made once with `openssl` in the scratchpad and exported as a password-protected `.p12` (`-legacy`, so `security import` reads it).
- **Secrets (owner's yes):** `MACOS_CODESIGN_P12_BASE64` and `MACOS_CODESIGN_P12_PASSWORD` on the repo. The private key lives only there (and in the owner's password manager if they want it); the scratch files are deleted after `gh secret set`.
- **Committed public parts:** `macos/signing/agent-office-codesign.cer` (DER), and two code requirements: `macos/signing/agent-office.req` = `identifier "local.agent-office" and certificate leaf = H"<sha1 of the DER>"`, `macos/signing/notifier.req` = the same with `identifier "local.agent-office.notifier"`. `crates/agent-office/src/signing.rs` holds both with `include_str!` for `add-self-update` to verify downloads with.
- `macos/notifier/build.sh` takes `CODESIGN_IDENTITY` (default `-`, ad hoc, as today) and `CODESIGN_KEYCHAIN` (optional), and signs with `--timestamp=none`. Local builds don't change.
- **`.p12` format:** exported with `-keypbe PBE-SHA1-3DES -certpbe PBE-SHA1-3DES -macalg sha1`; `security import` refuses OpenSSL's newer default (MAC verification fails).
- **Requirement text:** `codesign --verify -R="<text>"` takes the requirement text as it is, with no leading `=`.
- **Checked 12/6/2026 (task 0.4):** certificate SHA-1 `d5bdb8d0551ce36a24c43a94c5343ee8da328834`, valid to 12/3/2036. Through a temporary keychain made with D3's steps, a dev binary signed with `--identifier local.agent-office --timestamp=none` got exactly the designated requirement above and passed `codesign --verify --strict -R=`; the same binary signed ad hoc failed it. `security find-identity -p codesigning` lists the self-signed identity as not valid (untrusted root), and `codesign --sign` by name works regardless. The owner's keychain search list was saved and restored. The secrets were set and read back; the private key files were deleted.
- **Proven before merge:** task 0.4 signs a scratch binary on this Mac from the `.p12`, through a fresh temporary keychain with exactly the CI steps in D3, and checks it with `codesign --verify --strict -R=` and the committed requirement, then deletes that keychain.
- Why this works without Apple: the updater and `gh` don't quarantine what they download, so Gatekeeper never assesses it; macOS ties the notifier's notification permission to a code requirement, which stays the same across builds signed with this certificate. The cut-over checks the second half for real (group 7).
- **Rotation:** a new certificate changes the pinned requirement, so the first release signed with it must be installed by hand. Ten years makes that unlikely.

### D5. Release Contents and Install

- Layout inside the tarball is the layout `service install` already expects: `bin/agent-office` with `notifier/AgentOfficeNotifier.app` beside `bin/`. No code change in the notifier search.
- `build.sh` sets the copied `Info.plist`'s `CFBundleShortVersionString` and `CFBundleVersion` to the `MAJOR.MINOR.PATCH` core of `AGENT_OFFICE_VERSION` and adds the whole version as `AgentOfficeVersion` (all left alone when unset), before signing.
- README "Install From a Release": `gh release download <tag> --repo jedibatman/agent-office --pattern 'agent-office-*-aarch64-apple-darwin.tar.gz*' --dir <folder>`, `shasum -a 256 -c`, `tar -xzf`, then `<folder>/agent-office-<version>/bin/agent-office service install`. No tag means the latest stable release. Building from source stays documented.

### D6. Plugin From the Binary

- `crates/agent-office/src/plugin_install.rs` embeds `plugin/` with `include_dir!` (as `shell.rs` embeds `web/dist`).
- `service install` writes `<home>/claude-plugin/`: `.claude-plugin/marketplace.json` (name `agent-office`, owner `jedibatman`, one plugin with `source: "./plugin"`) and `plugin/` with every embedded file, `plugin/.claude-plugin/plugin.json`'s `version` set to `VERSION`. It writes into `<home>/claude-plugin.tmp-<pid>`, then swaps the two folders in one step with `renamex_np(…, RENAME_SWAP)` (a plain `rename` when there is no earlier folder) and removes the old copy, so Claude Code never sees a missing or half-written folder. Mode 0700 like the home. Work folders an earlier cut-short write left (`claude-plugin.tmp-<digits>`) are swept by every write when the process that made them is gone, and all of them by `service uninstall`. A plugin write failure is a warning in the install report, keeps the earlier copy and skips the refresh (like the notifier step).
- Once the service has started (so a failed start isn't held up by `claude`), and whenever `claude` is on the `PATH` the install saw, it runs `claude plugin marketplace update agent-office` and `claude plugin update agent-office@agent-office --scope user`, each with a 60 s limit. A missing `claude`, a failure or a timeout is a warning in the install report, never an install failure.
- The marketplace stays registered wherever the owner registered it, and the refresh runs on every install: it refreshes from wherever the user-scope marketplace is registered. While that is still the checkout, it refreshes from the checkout, as today; once the owner has moved it to `<home>/claude-plugin` (a one-time step, group 7; README) it picks up the plugin the binary just wrote. A failed plugin write is a warning in the install report, keeps the earlier copy and skips the refresh.
- The repo's own `.claude-plugin/marketplace.json` stays for source installs and tests.
- The hooks already exit 0 for an event the binary doesn't know (`cli/hook.rs`), pinned by the existing test `hook_unknown_event_exits_0` in `tests/hooks.rs`; an older binary under a newer plugin depends on it.
- `build.rs` adds `rerun-if-changed=../../plugin`, so a local build never embeds a stale plugin.
- `plugin_install::refresh` is public: `add-self-update` calls it after a swap.

### D7. `service check`

`agent-office service check --home <dir>`: refuses with `already_running` when the service lock in `<dir>` is held (it must never touch a live database); otherwise opens or creates `<dir>/agent-office.sqlite`, applies migrations, runs `PRAGMA integrity_check` and `PRAGMA foreign_key_check`, closes, and prints `{"version": VERSION, "schema": <n>, "integrity": "ok"}`. `--home` must be an absolute path; a missing folder is created with mode 0700. Any failure prints `{code, detail}` and exits 1; a database newer than the build gives the existing schema error. Used by the smoke test here and by the update preflight in `add-self-update` on a copy of the live database.

## Planner's Calls

Decisions this design makes that the owner didn't state; the plan page asks about the ones marked Q.

- Q1: the reading of the two Other answers (D1).
- Q2: pruning prereleases to the newest 20, which deletes old prereleases and their tags on every merge (D3).
- Q3: CI runs a smoke test, not the test suites; tests stay local before merge (Non-Goals).
- Docs-only merges (`docs/`, `openspec/`, Markdown outside `plugin/`) build nothing (D3).
- `next-version: 0.1.0`: the first prereleases are `0.1.0-pre.N` until the owner tags a stable version (D2).
- The plugin refresh runs on every `service install` (D6).

## Global Constraints

- Version strings: semver 2.0. Prerelease label `pre`. Tag prefix `v`. Dev builds `0.0.0-dev+<sha>`.
- Bundle ids and labels unchanged: `local.agent-office`, `local.agent-office.notifier`.
- Asset names: `agent-office-<version>-aarch64-apple-darwin.tar.gz` and `.tar.gz.sha256`.
- Prereleases kept: 20. Plugin refresh limit: 60 s per command.
- No secret in the repo, a log or a page. No absolute local paths in code comments, docs or commits. Commits and tags never signed with GPG or SSH keys (code signing of the binary is a different thing and is in scope).

## Interfaces

| Group | Consumes | Produces |
|---|---|---|
| 1 Version | — | `version::VERSION`, `--version`, `/ping` version, `service status` version |
| 2 Service check | `VERSION`, `ao_core` migrations | `agent-office service check --home` |
| 3 Plugin install | `VERSION`, `launchd::install` report | `plugin_install::{write, refresh}` (public), `launchd::install_notifier` made public, `<home>/claude-plugin/` |
| 4 Signing parts | the certificate (group 0) | `macos/signing/*`, `signing::{AGENT_OFFICE_REQ, NOTIFIER_REQ}`, `build.sh` identity and version |
| 5 Workflow | groups 1–4, `GitVersion.yml` | `.github/workflows/release.yml` |
| 6 Docs | all | README, roadmap, design amendment |

## Review Focus

- The workflow can't publish a release whose version doesn't match its tag, or publish twice.
- `service check` can never open a database a running service holds.
- The plugin folder swap is atomic and a failed refresh never fails the install.
- No secret or local path leaks into logs, the repo or the release.

## Risks / Trade-offs

- **CI minutes.** A macOS build per merge; the private allowance runs out with heavy merging. A burst of merges builds only the newest (a waiting run is replaced). GitHub stops the runs at a zero spending limit rather than billing. Docs-only merges skip; caches help.
- **Self-signed identity unproven for notifications.** If macOS still asks to switch the notifier on after an update, the fallback is an Apple Developer ID (owner's call then).
- **GitVersion behaviour.** Checked in group 0 before the workflow depends on it.
- **Plugin refresh from `service install`** now touches Claude Code's user config on every install, as the README asks by hand today.
- **Signing secrets share a job with dependency code.** The one job builds the web UI and the binary (running dependencies' build scripts) while the signing key is in a keychain. Mitigations: lockfiles (`--locked`, `--frozen-lockfile`), pinned actions, the key imported non-extractable (`-x`), the checkout holding no token. Deferred hardening: build and sign in separate jobs, so dependency code never shares a job with the signing secrets.

## Assumptions

- `gh release download` and `tar` don't set the quarantine attribute (checked at cut-over with `xattr`).
- GitHub's `macos-15` runner image is Apple Silicon and has Xcode command line tools (`swiftc`, `codesign`).
- Claude Code accepts a local folder marketplace and refreshes a plugin whose `version` changed.

## Baseline

At `bfc4176` (`origin/main` 5ee3acd merged) every Rust acceptance command passed (`cargo build`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`), and so did `pnpm --dir web typecheck` and `pnpm --dir web test`. Nothing is pre-existing.

## Review Record

| Round | Reviewer | Material findings | Changes |
|---|---|---|---|
| 1 | Fresh plan reviewer (general-purpose subagent) | 7 material, 10 minor across both changes: race between the run gate and the restart; GitVersion repeating versions under its own prerelease tags; docs filter skipping plugin-only merges; CI keychain steps unproven before merge; retries of one version failing; CLI tests not writable as written; planner's calls not marked | All applied: runner hold under the gate, service runs every install (CLI delegates), re-run vs repeated-version guard, paths re-include for plugin/, keychain steps and a local signing proof in 0.4, clean retries, test-hook stand-ins, Planner's Calls sections; minors applied |
| 2 | Same reviewer, confirmation pass | 2 material (reusing the shutdown flag as the run hold; the agent install route undefined and the CLI wait too short), 5 minor | Separate `hold_new_runs` flag and a locked gate; `/update/install` runs steps 1–5 before answering, CLI 300 s then 60 s; tag re-run compares the tag's commit; agents limited to channel, Q6 added; keychain list saved and restored; test wait override |
| 3 | Same reviewer, confirmation pass | 0 material, 3 minor (gate lock wording, a test that wouldn't fail first, a leftover phrase) — "No further material findings" | Minors applied |
