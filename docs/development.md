# Agent Office Development

How to build, test and change Agent Office from source; how the parts fit together is in the [architecture overview](architecture/README.md).

## Repo Layout

| Path | What It Holds |
|---|---|
| `crates/ao-core/` | The store: models, page shapes, answers, sessions, runs, migrations (`src/migrations/`) and events |
| `crates/agent-office/` | The `agent-office` binary: the CLI (`src/cli/`), the service (`src/service/`), self-update (`src/update/`), the LaunchAgent install (`src/launchd.rs`), and the agent-host seam (`src/host/mod.rs`) with the hook code and delivery text that hosts share in `src/host/hooks.rs` and `delivery.rs`, and one binding for each agent host: `src/host/claude_code/` and `src/host/codex/`. No `.rs` file under either crate's `src/`, outside `src/host/`, may name either of them, not even in a comment; `tests/seam.rs` checks that. |
| `web/` | The browser UI (Vue 3, Vite), its unit tests beside the code and its Playwright tests in `web/e2e/` |
| `plugin/` | The Claude Code plugin: hooks and the `agent-office` skill. The binary embeds it at build time. Its `SKILL.md` is also the source of Codex's skill ([Editing the Skill](#editing-the-skill)). |
| `codex/` | What goes into Codex: the hooks plugin (`hooks-plugin/`), and Codex's text for the marked parts of the skill (`skill-parts.md`). The binary embeds both, and writes them out as two plugins. **Don't change `hooks-plugin/` once a stable release has carried it.** Codex stops running all its hooks until the owner approves them again. `tests/codex_plugin.rs` holds its checksum and fails on any change. |
| `.claude-plugin/marketplace.json` | A marketplace file that lists `plugin/` from a checkout. Installs use `<home>/claude-plugin` instead ([operations.md](operations.md#install-the-claude-code-plugin)). |
| `macos/notifier/` | The app's main program (the notifier), a Swift package (`Package.swift`: the `AgentOfficeKit` library and its tests, and the `agent-office-notifier` executable), the app's `Info.plist`, its build, check, icon and version scripts |
| `macos/signing/` | The release signing certificate, the code requirements releases are checked against, and the update signing public keys (`update-keys.pub`) |
| `scripts/release/` | The release workflow's scripts and their tests |
| `.github/workflows/release.yml` | The release workflow ([operations.md](operations.md#releasing)) |
| `.github/workflows/test.yml` | Every test suite on a Mac, run before a stable release or by hand ([Tests](#tests)) |
| `.github/workflows/pr.yml` | The check on every pull request, `Linux suites`: the test suites that run on Linux ([Tests](#tests)) |
| `.github/ISSUE_TEMPLATE/`, `.github/pull_request_template.md` | The Bug Report and Request issue forms, the New Issue page's settings, and the pull request template ([Conventions](#conventions)) |
| `DESIGN.md` | The visual design system |
| `docs/` | The guide, operations, development, [architecture](architecture/), roadmap and decisions |
| `openspec/` | Specs (`openspec/specs/`) and changes (`openspec/changes/`, finished ones in `archive/`) |

## Prerequisites

- Rust, with `clippy` and `rustfmt`. [`rust-toolchain.toml`](../rust-toolchain.toml) names one exact version, so the format and lint checks agree on every machine and on GitHub. rustup installs it on first use. To move to a newer one, change the version there and fix what the checks then report.
- Node 24 and pnpm (the version is pinned in [`web/package.json`](../web/package.json)).
- Xcode or its command line tools, with Swift 6, for `swift` and `codesign`.
- macOS. The service, the notifier and the install are macOS only. Most of the tests also run on Linux ([Tests](#tests)), but Agent Office itself doesn't support it.
- For the tests on Linux, in place of macOS and Xcode: a C compiler (Ubuntu's `build-essential`), `jq`, `bsdtar` (`libarchive-tools`), Chromium with its system packages (`pnpm --dir web exec playwright install --with-deps chromium`), and Roboto as the default font, set by [`web/e2e/fonts.conf`](../web/e2e/fonts.conf). The layout tests measure text, and Ubuntu's own default font is much wider than the Mac's. [`pr.yml`](../.github/workflows/pr.yml) has the commands for Ubuntu 24.04.

## Build

Build the UI first: the release binary embeds `web/dist` and fails to build without it. A debug build without it serves a notice page instead (see [`build.rs`](../crates/agent-office/build.rs)).

```sh
pnpm --dir web install --frozen-lockfile
pnpm --dir web build
cargo build --release
macos/notifier/build.sh
```

The last step makes the one app, `${CARGO_TARGET_DIR:-target}/app/Agent Office.app`, so run `cargo build --release` first: it builds the Swift package with `swift build` (in `${CARGO_TARGET_DIR:-target}/notifier/swiftpm`) as `Contents/MacOS/Agent Office`, copies `$AGENT_OFFICE_BIN` (default `target/release/agent-office`; it exits 1 when that is missing) to `Contents/MacOS/agent-office`, and signs that binary (as `local.agent-office`) and then the app, ad hoc unless `CODESIGN_IDENTITY` is set. `sh macos/notifier/check-app.sh "target/app/Agent Office.app"` checks the result: the ids, `LSUIElement`, both executables, the icons and both signatures. `service install` refuses a bare `target/release/agent-office`, so install your build from the app, which copies it to `~/Applications`:

```sh
"target/app/Agent Office.app/Contents/MacOS/agent-office" service install
```

Don't open the built app with `open` or a double-click: it carries the installed app's id, so macOS would register the build in its place.

`pnpm --dir web dev` runs Vite's dev server, which forwards `/api` to a running service (`AGENT_OFFICE_PORT`, else 4790). Its headers are not the product's CSP.

## Editing the Skill

Both apps' skills come from one file, [`plugin/skills/agent-office/SKILL.md`](../plugin/skills/agent-office/SKILL.md). It is Claude Code's whole text. Where Codex needs other words, a pair of comments marks the part, `<!-- host:<name> -->` and `<!-- /host -->`, and [`codex/skill-parts.md`](../codex/skill-parts.md) has Codex's text under the same name.

- **A rule for both apps goes outside the markers.** Both agents then read it, and there is nothing more to do.
- **After a change inside a marked part, look at the same part in `codex/skill-parts.md`** and change it too if it needs it. Each part there records a short hash of Claude Code's text. `cargo test -p agent-office --test codex_plugin` fails until it matches, and names the part and the new hash. Put the hash in only once you have looked.
- **A new marked part needs both sides.** One that is missing on either side, misspelled or left open fails the same tests.

Then read both texts from top to bottom. No sentence may begin in one app and end in the other.

## Design and the App Icon

The visual design system is [`DESIGN.md`](../DESIGN.md), in the Google Labs DESIGN.md format: design tokens (colours for light and dark, type, spacing, radii, components) in its YAML front matter, and how to use them in its prose. `web/src/theme.css` mirrors the tokens. The web tests fail if the two drift apart or a text colour pair falls below WCAG AA. Change both together, then check `DESIGN.md` against the format with `pnpm --dir web design:lint`.

The notifier's icon, `macos/notifier/AppIcon.icns`, is committed, so a build doesn't need to make it. So is the menu bar icon, `macos/notifier/MenuIcon.png` (18 px) and `MenuIcon@2x.png` (36 px), which `make-icon.sh` renders from the one-colour `web/src/assets/menu-icon.svg` (Lucide's `lamp-desk`). Re-run `macos/notifier/make-icon.sh` whenever an icon master in `web/src/assets/` changes, and commit the new files. It needs macOS's `iconutil` and the web dependencies installed with their Playwright Chromium (`pnpm --dir web exec playwright install chromium`).

## Tests

| Command | What It Checks |
|---|---|
| `cargo test` | The Rust crates: store, service, CLI, hooks, install and plugin files |
| `cargo fmt --check` | The Rust format |
| `cargo clippy --all-targets -- -D warnings` | Lints in the Rust code, tests included |
| `swift test --package-path macos/notifier` | The notifier's Swift logic in `AgentOfficeKit` (XCTest). It builds in `macos/notifier/.build/`, which git ignores |
| `pnpm --dir web typecheck` | The UI's types (`vue-tsc`) |
| `pnpm --dir web test` | The UI's unit tests (Vitest). Build the UI first: some read `web/dist`. Includes the `DESIGN.md` and `theme.css` match, and the issue forms against the area table in [Conventions](#conventions) |
| `pnpm --dir web e2e` | The browser tests (Playwright, Chromium). Build the UI and `cargo build` first: each test starts its own service from `target/debug/agent-office`, or the binary in `AO_BIN`. The page-load test holds an idle Mac to 200 ms; on GitHub's slower machines, `test.yml` and `pr.yml` set `AO_LOAD_LIMIT_MS` to 500, the test for long tasks while code is coloured allows 500 ms instead of 250 on Linux, and a failed test is tried twice more: one that then passes is listed as flaky, and is worth fixing. To find such tests here, run the suite slowed down with `AO_LOAD_LIMIT_MS=1000 taskpolicy -b pnpm --dir web e2e`. A `test.only` left behind fails the run on GitHub. |
| `pnpm --dir web design:lint` | `DESIGN.md` against its format |
| `sh scripts/release/test.sh` | The release scripts (including `notices.sh` and `feed.sh`), the release workflow's path filter and its `feed` job, that `test.yml` and `pr.yml` run the suites here, and that nothing in `pr.yml` was changed or added unnoticed, with a fake `gh`, `git`, `cargo`, `pnpm` and `minisign` |
| `sh scripts/release/notices.sh --check` | `THIRD-PARTY-NOTICES.md` matches the dependencies; after a dependency change, run it without `--check` and commit the file. Run it on Apple silicon: the web list includes a build tool made only for Apple silicon, so on an Intel Mac or on Linux the check differs |
| `sh scripts/docs/test.sh` | The docs link checker's own tests |
| `sh scripts/docs/check-links.sh` | Every relative link in the living docs resolves; prints each broken one |

Tests swap the service's outside programs for stand-ins through test hooks, which work only in debug builds with `AGENT_OFFICE_TEST_HOOKS=1`. `AGENT_OFFICE_RESUME_PROGRAM` names the program a reopen run starts in place of the agent host's (`claude`); `AGENT_OFFICE_OSASCRIPT` and `AGENT_OFFICE_NOTIFIER` do the same for the dialog and the notifier, and `AGENT_OFFICE_RUN_*_MS` shorten the runner's timings. A test that expects a run must give its records folder an empty `sessions/` folder, or the run is held back with `no_session_records`.

`AGENT_OFFICE_WAKE_FOLDER` names the one folder in which the program that wakes an idle session (`codex`) is looked for, in place of the usual three, and `AGENT_OFFICE_WAKE_*_MS` shorten the wake loop's timings. With test hooks on and no folder set, no program is found and no wake runs, so a test can't reach a real session. A wake also needs the session's records in `.codex` in the test's own `HOME`. A test whose session holds its lock must therefore turn test hooks on ([`tests/wake.rs`](../crates/agent-office/tests/wake.rs)).

A dev or test service posts notifications through the installed app only when it runs on the installed service's home (the service's plist names it); on any other home, such as a `cargo run -- service run` on a scratch home, it posts nothing unless `AGENT_OFFICE_NOTIFIER` names a stand-in. The browser tests also run their services with `HOME` set to a folder in their temporary folder.

The dialog stand-in, [`fake-osascript.sh`](../crates/agent-office/tests/fixtures/fake-osascript.sh), answers both confirm dialogs, unattended reopen's and the one in front of Install Automatically; `dialog_service` in [`tests/common/mod.rs`](../crates/agent-office/tests/common/mod.rs) starts a service with it. With test hooks on and `AGENT_OFFICE_OSASCRIPT` unset, a dialog declines without running anything.

`AGENT_OFFICE_TEST_OPENER` names the program that opens the browser or a session in place of `osascript`. Any debug build reads it, test hooks or not; with test hooks on and none set, opening fails and starts nothing. The browser tests give every service a stand-in that records what it was asked to open ([`harness.ts`](../web/e2e/harness.ts)).

**Update tests.** Under test hooks nothing reaches the real feed, `codesign` or `launchctl`; with a stand-in unset, the step fails closed. The pieces, mostly in [`tests/common/mod.rs`](../crates/agent-office/tests/common/mod.rs):

- **The feed server.** `feed_server(dir)` serves a folder over plain HTTP on `127.0.0.1` and logs each request. `AGENT_OFFICE_TEST_FEED_URL` points the update code at it in place of `https://github.com/<repo>/releases/download/`. Without it, a check makes no request and records `fetch_failed` "no test feed".
- **The test key.** [`tests/fixtures/feed/`](../crates/agent-office/tests/fixtures/feed/) holds a committed test key pair, which `AGENT_OFFICE_TEST_UPDATE_PUBKEY` makes trusted beside the built-in keys. Release builds never read that variable. The same folder holds fixed feeds (`available`, `none`, `bad`, `bad-signature`) signed with the test key. `feed_fixtures_verify_with_test_key` fails when they drift; rewrite them with `cargo test -p agent-office --test feed_fixtures -- --ignored regenerate_feed_fixtures`, which a change to `AGENT_OFFICE_REPO` also needs.
- **The fake release.** `fake_release(feed, version, check_exit)` writes a release tarball holding one `Agent Office.app`, and a signed `prerelease.json` naming it. The app's `agent-office` is a shell script: `--version` prints the version, `service check` exits `check_exit`, and `service install` logs its arguments. Test services run with `HOME` set to a test folder beside their home, so an update's swap goes into that folder's `Applications`, never the real one.
- **`codesign` and `launchctl`.** `AGENT_OFFICE_TEST_CODESIGN` and `AGENT_OFFICE_TEST_LAUNCHCTL` name [`fake-codesign.sh`](../crates/agent-office/tests/fixtures/fake-codesign.sh) (exits `AO_FAKE_CODESIGN_EXIT`) and [`fake-launchctl.sh`](../crates/agent-office/tests/fixtures/fake-launchctl.sh) (stands in for `launchctl` and `lsregister`, logging to `AO_FAKE_LAUNCHCTL_LOG`). The fake release is unsigned, so every test that installs it sets the fake `codesign`. Only the ignored `real_codesign_rejects_adhoc_binary` runs the real one.
- **Timings.** `AGENT_OFFICE_UPDATE_FIRST_CHECK_MS`, `AGENT_OFFICE_UPDATE_CHECK_MS`, `AGENT_OFFICE_UPDATE_RELOOK_MS`, `AGENT_OFFICE_UPDATE_FETCH_MS` and `AGENT_OFFICE_UPDATE_DOWNLOAD_MS` shorten the service's update timers and limits, and `AGENT_OFFICE_TEST_UPDATE_WAIT_MS` the CLI's wait for the restarted service.

`sh scripts/release/test.sh` covers the update feed too: `feed.sh` rebuilding both manifests, comparing versions as semver, skipping unchanged manifests, refusing a legacy signature, an empty tarball or another repo, accepting any listed key, and uploading only after every signature verifies; the guard's `released` output on a re-run; `prune.sh` never deleting `update-feed`; and the workflow giving the signing secret to the `feed` job alone.

On GitHub, two workflows run the commands in the table:

- **[`pr.yml`](../.github/workflows/pr.yml)** runs on Linux for every pull request, one that changes only docs included, as the check `Linux suites`. It runs all of them but the Swift tests and the notices check. GitHub doesn't require it yet, so wait for it to pass before you merge.
- **[`test.yml`](../.github/workflows/test.yml)** runs on a Mac, all of them but the notices check, which the release build runs. A stable release waits for it, and `gh workflow run test.yml --ref <branch>` starts it by hand.

**What Linux leaves out.** Besides the Swift tests, eleven Rust tests are ignored there because they need a macOS tool (`plutil`, `PlistBuddy`, `xattr` or `chflags`): six in [`tests/launchd.rs`](../crates/agent-office/tests/launchd.rs), three in [`tests/notifier_bundle.rs`](../crates/agent-office/tests/notifier_bundle.rs) and two in [`update/install.rs`](../crates/agent-office/src/update/install.rs). One browser test, in [`comments.spec.ts`](../web/e2e/comments.spec.ts), is skipped because it needs the Mac's font. Each says why where it is ignored or skipped. A few functions also have a Linux version that only the tests use, so Linux never runs the Mac's ([list](architecture/bindings/platform/macos.md#unix-only-and-macos-only-code)).

**Changing Mac code.** A change to Mac code needs the Mac suite too before it merges, on your Mac or with `gh workflow run test.yml --ref <branch>`. A merge to `main` publishes its prerelease without running any tests, so nothing else runs the Mac-only tests first. Mac code is everything in `macos/`, and in `crates/agent-office/src/`: `launchd.rs`, `launcher.rs`, `paths.rs`, `update/`, `cli/update.rs`, and `auth.rs`, `dialog.rs`, `lock.rs`, `process.rs` and `runner.rs` in `service/`. It is also the scripts in `scripts/release/` except `feed.sh`: the release runs them on a Mac, whose `sh`, `sed` and `awk` differ from Linux's. It runs `feed.sh` on Linux, where `pr.yml` tests it. [`ThreadCard.vue`](../web/src/comment/ThreadCard.vue) and [`CommentSurface.vue`](../web/src/comment/CommentSurface.vue) are Mac code too: the browser test that Linux skips is the one that checks that a sent thread stays in sight when the page rewraps.

**Adding or changing a command.** A new test command goes in the table, `test.yml` and `pr.yml`; `sh scripts/release/test.sh` fails when one is missing. If it can't run on Linux, add it to the commands that `linux_suites` filters out in [that script](../scripts/release/test.sh) instead of adding it to `pr.yml`. The script also lists every setting and setup command that `pr.yml` may hold, so a deliberate change to a setup step or to the time limit goes in both files.

## Conventions

- **Plans.** Each piece of work is an OpenSpec change in `openspec/changes/`: a proposal, a design, spec deltas and a task list. Keep its tasks ticked as work lands, and archive it on its branch before it merges. Specs that are in force live in [`openspec/specs/`](../openspec/specs/).
- **Roadmap.** [`docs/roadmap.md`](roadmap.md) maps milestones to changes. It is the full list of work and its status; an issue's labels show only that issue's own stage.
- **Issues.** A bug or request can start as a [GitHub issue](https://github.com/jedibatman/agent-office/issues/new/choose), by anyone, through the Bug Report or Request form. A change doesn't need one.
  - **Links.** The change that picks an issue up links it in the first paragraph of its proposal's Why. Its pull request says `Closes #<number>`, so the merge closes the issue. A roadmap row marked "Not yet proposed" can link its issue in the OpenSpec Change column.
  - **Stage.** Whoever moves the work moves the label. If the issue and the roadmap disagree, the roadmap is right.

    | Issue | Means | Set When |
    |---|---|---|
    | Open, neither label | Received | It is filed |
    | `planned` | It has a roadmap row or a proposed change | The row or change is added |
    | `in progress`, in place of `planned` | Its plan is approved and it is being built | The plan is approved |
    | Closed | Done, or won't be done | The pull request merges, or the owner closes it |

  - **Agents.** Filing, labelling, commenting on or closing an issue needs the owner's yes. `gh issue create --template` can't use the forms, so pass `--title`, `--body` with each of the form's field labels as a `###` heading over its answer, and `--label bug` or `--label enhancement`.
  - **Fixed names.** The forms' file names and field ids don't change: a link can open a form with its text fields filled in, such as `issues/new?template=bug.yml&version=0.1.0`.
  - **Areas.** Both forms offer the areas below, and the table says which specs in [`openspec/specs/`](../openspec/specs/) each covers. A new spec folder needs a place here. `web/src/repo/issueForms.test.ts` fails when the forms, this table and the spec folders don't match.

    | Area | Capabilities |
    |---|---|
    | Browser UI | `browser-ui`, `browser-api`, `browser-access`, `live-updates`, `visual-identity` |
    | Service and CLI | `service-lifecycle`, `cli`, `agent-socket-api`, `page-store`, `answers`, `unattended-reopen` |
    | Claude Code plugin | `claude-code-plugin`, `codex-plugin`, `session-tracking`, `session-wake` |
    | Mac app and menu bar | `mac-app`, `status-menu` |
    | Notifications | `notifications` |
    | Releases and updates | `release-delivery`, `self-update` |
    | Docs | None |
    | Not sure | None |

- **Agent instructions.** [`AGENTS.md`](../AGENTS.md) at the repo root holds the rules agents follow here (`CLAUDE.md` only imports it), with a map of where each doc lives and the rules for keeping docs current, including the clean-room rule: never open, search or quote the code, binary or repository of It (itcan.do).
- **Languages.** Service and CLI in Rust, browser UI in TypeScript, Claude Code integration as a plugin (hooks plus a skill).
- **Design citations.** A code comment that cites a design decision names its change: `(add-card-layout D5)`, not `(design D5)`.
- **Commits.** No absolute paths from your own machine (your home folder and below) in commits, docs or code comments; use repo-relative paths. Commits and tags are never signed.
