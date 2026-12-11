# Design: Add Self-Update

## Context

See `proposal.md` for why. Sources: [`add-release-builds`](../archive/2026-12-06-add-release-builds/) (its D1 owner choices, the version, signing, `service check` and plugin install), the roadmap's Direction section, the main specs `service-lifecycle`, `browser-api`, `browser-ui`, `live-updates`, `agent-socket-api`, `cli`, `claude-code-plugin`, `notifications` and `unattended-reopen`, the install code in `launchd.rs`, the runner in `service/runner.rs`, the release scripts in `scripts/release/`, the owner's answers on `release-updates-direction`, and the owner's redesign of delivery on 12/11/2026 (D1). Nothing here comes from It.

**Shape of the change.** One installer used three ways (CLI, Install Now, automatic), a checker task in the service that reads a signed manifest over HTTPS, two small tables, four browser routes, three agent routes, one event, a second notifier verb, a Settings section with a Last Install line, a header notice, and a CI step that signs and uploads the manifests.

## Goals / Non-Goals

**Goals:**
- The installed app knows when a newer release is out on its channel, within 6 hours or at once on Check Now, with nothing extra installed (no `gh`, no GitHub account).
- One click, one command, or nothing at all (Install Automatically) installs it.
- Every check that can stop a bad update runs before the swap, since nothing is rolled back.

**Non-Goals:**
- Rollback or downgrade (fail forward, owner 12/5/2026). Backups are a record only.
- First install for other people (a follow-up change), Intel Macs, delta updates, or a separate updater app.
- Updating agent sessions already open: they pick up the plugin on `/reload-plugins` or restart, as today.

## Plan Corrections (12/11/2026)

A drift review against main 042abe6 found the plan written 12/6/2026 behind the code. These corrections are the planner's, not new product decisions; each is folded into the D-section named.

1. Browser JSON fields are snake_case, as `browser-api` requires everywhere (D6).
2. `installing` is stored in `update_state.installing_json`, set and cleared by committed store writes, so `UpdateChanged` always follows a commit; it is cleared at every start and on every path that doesn't restart (D2, D4).
3. The running version lives in `crates/agent-office/src/version.rs`; `ao_core::updates` takes whether the build is a prerelease or dev build as an argument (D2).
4. The start-up integration check runs only for the installed binary in its own home, through `host::integration_version` (D4 step 8).
5. Out-of-process service tests use debug-only test-hook timings; pure timer logic stays in in-process tests with a paused clock (D3, D5).
6. e2e tests drive the real service against fixture data, not a fake-state route (D3; since 12/11/2026 a local feed server with signed fixture manifests, `AGENT_OFFICE_TEST_FEED_URL`, in place of the fake `gh`).
7. Update notifications use a second helper verb, `post-update`, whose click opens `/settings/updates` through `agent-office open --updates` (D8).
8. Specs in force that this change contradicts get MODIFIED deltas (specs).
9. Test files and names match the repo: `crates/ao-core/tests/db.rs`, `crates/ao-core/tests/updates.rs`, `crates/agent-office/tests/notify.rs`, `api_*` browser tests; bad bodies are 422 `invalid_data` (tasks).
10. Update errors are a separate type in the binary crate with a fixed code, HTTP status and CLI exit code each (D10).
11. Agent routes are plural like the others: `POST /updates/check|settings|install` (D9).
12. `service::run` returns how it stopped, so `service run` can exit 75 (D4 step 7).
13. Web files: `useUpdates` in `web/src/live.ts`, the event in `web/src/types.ts`, the header notice inline in `web/src/App.vue` (D6).
14. `semver` and `sha2` become normal dependencies of `crates/agent-office` (tasks 2, 3).
15. Docs follow AGENTS.md's Keeping Docs Current; recovery text goes in `docs/operations.md`, not the README (D4, tasks 10).
16. Task 0.1's facts were rechecked on 12/11/2026 (tasks 0).

## Decisions

### D1. Owner Choices

Recorded in `add-release-builds` D1 (12/6/2026). Those that shape this change: own updater; private repo through the owner's `gh` login (reversed 12/11/2026, below); Notify by default with Install Automatically as a setting; this Mac on Prerelease; self-signed certificate; plugin inside the binary.

**Delivery redesign (owner, 12/11/2026).** On the pages `add-self-update-delivery` (v1) and `add-self-update-home` (v1) the owner reversed the 12/6 "private repo through the owner's `gh` login" choice, which had been a row in `add-release-builds` D1's table rather than a question put to the owner:

- Updates work for anyone with nothing extra installed: no `gh`, no GitHub account.
- One public repo, cleaned first in a separate change ("Open-source agent-office: clean public repo"). Releases stay on GitHub Releases.
- Proof of origin: an Ed25519-signed manifest in minisign format, plus the existing pinned code signature.
- First install for other people is a follow-up, out of scope here. Apple silicon only.
- Our own updater, using `minisign-verify` and `sha2`. The owner rejected `/usr/bin/curl` and the `self_update` crate.

**Last Install line (owner, 12/11/2026).** On the page `add-self-update-decisions` (v1) the owner asked for a persistent Last Install line in Settings › Updates, with the wording in D6.

**Plan approval (12/6/2026).** The owner approved the M6 plan on the page `add-release-builds-plan` (version v1) with: Q4 automatic installs at any quiet moment; Q5 no native dialog to turn on Install Automatically; Q6 agents may install with `agent-office update` (they can't change the mode). Approval covers implementing this change after `add-release-builds`, and archiving it on its branch once review is clean; every step outside the repo still gets its own yes.

**Plan approval (12/11/2026).** The owner approved this plan on the page `add-self-update-plan` (version v1): Q7 yes (secrets in a protected `release` environment plus a `v*` tag ruleset, applied in task 0.3 with its own yes); sequencing: start building now and move the branch onto the public repo before the pull request. Approval covers implementing this change and archiving it on its branch once review is clean; every step outside the repo still gets its own yes.

### D2. Settings and State (Schema 9)

Migration `crates/ao-core/src/migrations/0009_updates.sql`, a plain migration (no rebuild, no backup file). 6 is block pages, 7 is `add-agent-host-seam`'s `records_dir` rename and 8 is `add-message-replies`; recheck the number against `origin/main` before merging (AGENTS.md, Migration Numbers).

- `update_setting`, one row: `mode TEXT NOT NULL DEFAULT 'notify'` (`off`, `notify`, `auto`), `channel TEXT` (`stable`, `prerelease`, or NULL), `changed_ms`.
- `update_state`, one row: `last_check_ms`, `last_error` (a code and a one-line detail, stored as `last_error_code` and `last_error_detail`), `latest_version`, `latest_tag`, `latest_url` (the release page, `https://github.com/<repo>/releases/tag/<tag>`, built from the repo constant and the tag, never taken from the manifest), `notified_version`, `skipped_json` (versions whose preflight failed), `last_install_json` (`{from, to, outcome, ms}`; `to` is the version asked for or else the last one found, and null only when neither is known), `installing_json` (`{to, started_ms}` or NULL).

**The running version.** `VERSION` lives in `crates/agent-office/src/version.rs`; `ao-core` doesn't know it. `ao_core::updates` takes `prerelease_build: bool` where it resolves the channel: a NULL channel reads as `prerelease` when the running build is a prerelease or dev build, `stable` otherwise. `crates/agent-office/src/update/mod.rs` computes the flag once with `semver` (a dev build, `0.0.0-dev+<commit>`, has a prerelease part) and the setting carries `channel_picked` (false while NULL).

**Writes and events.** `ao_core::updates` adds `Store` methods that read and write both rows. Each real change runs in one write transaction and emits `Event::UpdateChanged` there, so it goes out only after the commit (`live-updates`); a write that changes nothing sends nothing. A setting change that changes the channel in force also clears `latest` in the same write (`notified_version` is kept), so a release the old channel found is never offered on the new one; the checker runs one check at a time and drops a release it found if the channel changed before it records (group 2 review, 12/11/2026). Ending an install clears `installing` and records `last_install` in one write, so it sends one event. Two more `Store` methods serve the installer: `Store::last_person_answer_ms()`, the newest `made_ms` of a person-made answer (`made_by_person = 1`; agent-made answers don't count, since the window is about the owner being active; coordinator's call, 12/11/2026), and `Store::vacuum_into(path)`, which runs `VACUUM INTO` on the store's own connection on the store thread, so no second connection opens the database (`service-lifecycle`, Single Writer Store). `Event::UpdateChanged` carries no fields (`{"type": "update_changed"}` on the wire); the UI reloads `GET /api/updates`.

**`installing`.** Set by a committed write once an install in the service has passed its early refusals (D4), as `{to, started_ms}`, so Settings shows the install for its whole run. Cleared by a committed write on every installer path that doesn't restart. Left set by the restart path (D4 step 7) and cleared at every service start before anything else reads `update_state` (D4 step 8). The CLI's own path (service stopped) never sets it.

An older build refuses schema 9 (the usual rule; fail forward).

### D3. Check

- A service task: first check 2 minutes after start, then every 6 hours, and on Check Now. Mode Off still allows Check Now; the timer doesn't run.
- **The feed.** CI keeps one GitHub release with the fixed, non-semver tag `update-feed`, marked prerelease, holding `stable.json`, `prerelease.json` and a `.minisig` signature beside each (D11). A check is two plain HTTPS GETs and no GitHub API call: `https://github.com/<repo>/releases/download/update-feed/<channel>.json` and the same URL with `.minisig`, with `<repo>` the build constant `AGENT_OFFICE_REPO` (the public repo's slug, set by the clean-public-repo change): `build.rs` exports it from the environment variable of that name, defaulting to that slug, and the workflow sets the same variable once at its top, which `feed.sh` checks (D11). Nothing is signed in, so there is no token anywhere.
- **Verify, then parse.** The signature is checked over the manifest's raw bytes with `minisign-verify` against the public keys built into the binary, before any parsing. Then the bytes must be a manifest `{schema: 1, channel, version, tag, url, asset, sha256, size, published_ms}` with: `channel` the one asked for (a mismatch is refused, so `prerelease.json` can't be served as `stable.json`); `version` semver, with no prerelease part on `stable`; `tag` exactly `v<version>`; `asset` exactly `agent-office-<version>-aarch64-apple-darwin.tar.gz`; `url` exactly `https://github.com/<repo>/releases/download/<tag>/<asset>`; `sha256` 64 hex digits; `size` positive and at most 256 MiB.
- **Available** when the manifest's version is above the running `VERSION` and not in `skipped`. A version held back (D4 step 2) only stops automatic installs (D5); `GET /api/updates` and `/updates/check` still report it as available, so Install Now stays. The `.sha256` release asset stays for people installing by hand; the updater checks only the manifest's `sha256`.
- **No release yet.** A 404 for the channel's manifest means nothing is published on that channel yet (before the first stable tag, say): the latest is cleared and no error is recorded.
- **Errors** set `last_error` without clearing what was last found: `fetch_failed` (a network error, any other HTTP status, or the 30 s limit), `bad_signature` (no built-in key verifies the signature, or the `.minisig` is missing), `bad_response` (the signed bytes aren't a valid manifest, by the rules above). The detail is one line of at most 200 characters naming the status or the error kind, never a URL with its query (GitHub's redirects carry signed queries; errors are stored through reqwest's `without_url`). A check never fails its route: Check Now answers with the state, error included. No notification for errors; Settings shows them.

**HTTP.** `update/http.rs` holds a small `Http` trait (`get` into memory with a byte cap, `download` to a file with a byte cap, each with a time limit) and its real implementation on `reqwest` 0.13 with `default-features = false, features = ["rustls", "system-proxy"]`: rustls with `rustls-platform-verifier`, so certificates are checked by macOS's own trust store and company root certificates work; HTTP/1.1 only. The client is built with `https_only(true)`, so a redirect to anything but HTTPS fails, and follows at most 5 redirects. Proxies: the environment's (`HTTPS_PROXY`, `NO_PROXY`) when set, else macOS's manual proxy settings, which `system-proxy` reads (reqwest 0.13.5); proxy auto-configuration (PAC), auto-discovery, the bypass list and proxies that need a sign-in aren't supported. Limits: 30 s for the manifest and for its signature, each body at most 64 KiB; 120 s for the archive, which may not exceed the manifest's `size` (reading stops at the first byte past it, and the partial file is removed). The module is `pub` (`update::http`), so `crates/agent-office/tests/update_http.rs` tests the real client's caps, time limits and HTTPS rule against the feed server; under test hooks `UpdateConfig` can shorten the two time limits (`AGENT_OFFICE_UPDATE_FETCH_MS`, `AGENT_OFFICE_UPDATE_DOWNLOAD_MS`).

**Dependency cost.** `hyper`, `hyper-util`, `http` and `tokio` are already dependencies, so `reqwest` adds itself, `rustls`, `aws-lc-rs` (the default rustls crypto provider, whose `aws-lc-sys` compiles C, as `rusqlite`'s bundled SQLite already does), `rustls-platform-verifier` (with `security-framework` on macOS), `system-configuration` (for `system-proxy`) and their helpers. `minisign-verify` has no dependencies; `sha2` moves from a dev-dependency. Task 2.1 records the real cost in a Dependency Cost note in this file: new crates in `Cargo.lock` (157 packages today), a clean release build's time and the release binary's size, before and after. If `aws-lc-sys` won't build on the release runner, `rustls-no-provider` with `ring` is the fallback; the choice is recorded with the numbers.

**Dependency Cost (task 2.1, measured 12/11/2026).** Resolved `reqwest` 0.13.5, `hyper-util` 0.1.21, `rustls` 0.23.49, `aws-lc-sys` 0.47.0, `minisign-verify` 0.3.2 and `minisign` 0.11.0 (dev). Checked against 0.13.5's feature table and source: its `rustls` feature turns on `aws-lc-rs` and `rustls-platform-verifier`, and the client verifies with the platform verifier unless roots are replaced; proxies from `HTTP_PROXY`/`HTTPS_PROXY`/`ALL_PROXY`/`NO_PROXY` apply by default with no feature; `system-proxy` (`hyper-util`'s `client-proxy-system`) fills in macOS's manual HTTP and HTTPS proxy settings for each scheme whose variable is unset, and reads nothing else (no PAC, auto-discovery or bypass list); `https_only` is also enforced on redirects; with default features off, HTTP/2 is off. Measured on an M4 Pro with Rust 1.90, a clean `cargo build --release -p agent-office` in a fresh target folder:

| Measure | Before | After |
|---|---|---|
| Packages in `Cargo.lock` | 157 | 254 (+97, counting Windows, Android and wasm crates the lock resolves but macOS never builds, and the `minisign` dev-dependency's) |
| Crates compiled for the release binary | 113 | 166 (+53) |
| Clean release build, wall clock | 23.1 s | 26.0 s |
| Clean release build, CPU time (user) | 110 s | 179 s |
| Release binary size | 9,576,720 bytes | 14,276,992 bytes (+4.7 MB) |

`aws-lc-sys` built locally without trouble, so `aws-lc-rs` stays the provider; the release runner proves it on the first release built from this branch.

**Keys.** `macos/signing/update-keys.pub` holds one or two Ed25519 minisign public keys (classic minisign, not its post-quantum algorithm; two only while rotating), one base64 line each, and the loader refuses a key of any other algorithm (`embedded_keys_must_be_ed25519`); lines starting `untrusted comment:` and blank lines are ignored. `update/manifest.rs` embeds the file with `include_str!` and parses it once; a signature is good when any embedded key verifies it. The secret key lives only in the public repo's Actions secrets (`UPDATE_SIGNING_KEY` and `UPDATE_SIGNING_KEY_PASSWORD`) and in the owner's offline backup, never on a page. Until task 0.3 commits the real key, the file holds only a comment line, so a build trusts no manifest and every check ends `bad_signature` (`no_embedded_keys_trust_nothing`).

**Timings and stand-ins.** `update/config.rs` builds `UpdateConfig::from_vars(get, test_hooks)` the way `RunnerConfig::from_vars` does: with test hooks on (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only; `service::hooks_requested` becomes `pub(crate)`), it reads the positive millisecond counts `AGENT_OFFICE_UPDATE_FIRST_CHECK_MS`, `AGENT_OFFICE_UPDATE_CHECK_MS`, `AGENT_OFFICE_UPDATE_RELOOK_MS`, `AGENT_OFFICE_UPDATE_FETCH_MS` and `AGENT_OFFICE_UPDATE_DOWNLOAD_MS`, the feed overrides `AGENT_OFFICE_TEST_FEED_URL` and `AGENT_OFFICE_TEST_UPDATE_PUBKEY`, and the stand-in programs `AGENT_OFFICE_TEST_CODESIGN` and `AGENT_OFFICE_TEST_LAUNCHCTL`; with them off it reads nothing. Out-of-process tests (`tests/service.rs`, `tests/notify.rs`, `tests/browser_api.rs`, `tests/cli.rs`, e2e) use these, since a paused tokio clock can't reach another process. Pure timer logic (`check_timer_stops_when_off`, the automatic loop in D5) is tested in-process with a paused clock. Unit tests use a fake `Http`.

**The test feed.** `AGENT_OFFICE_TEST_FEED_URL` (an `http://127.0.0.1:<port>/` base) replaces the prefix `https://github.com/<repo>/releases/download/` in every URL the update code fetches (manifest, signature and archive), after every rule above has been checked against the real prefix, so fixture manifests carry real GitHub URLs; with it set the client also allows plain HTTP and uses no proxy (`.no_proxy()`). `AGENT_OFFICE_TEST_UPDATE_PUBKEY` names a public key file whose key is accepted beside the built-in ones. Both are read only under test hooks, which release builds never have, so a release build trusts only `update-keys.pub` over HTTPS. Under test hooks nothing real is ever reached: with `AGENT_OFFICE_TEST_FEED_URL` unset a check or install makes no request and records `fetch_failed` with the detail "no test feed" (coordinator, 12/11/2026: a debug build without test hooks likewise has no feed and records "no feed in debug builds", so only release builds, dev-versioned or not, reach the real feed; `debug_build_without_hooks_makes_no_request`), and with `AGENT_OFFICE_TEST_CODESIGN` unset the code-signature check fails with `signature_mismatch` without running `codesign` (as an unset `AGENT_OFFICE_TEST_LAUNCHCTL` gives `swap_failed`). The committed test key pair is `crates/agent-office/tests/fixtures/feed/test-key.pub` and an unencrypted `test-key.key`, whose comment line says it is a test key that release builds never trust.

**The feed fixtures.** `feed_server(dir)` in `crates/agent-office/tests/common/mod.rs` serves a folder over HTTP/1.1 on `127.0.0.1:0` from a thread, logs each request path (so a test can tell nothing was downloaded), answers 404 for missing files, and can delay or drop the archive (`slow`, `missing`). `fake_release(feed, version, check_exit)` writes `agent-office-<version>-aarch64-apple-darwin.tar.gz` into `v<version>/` in the release-delivery layout (`agent-office-<version>/bin/agent-office`, `agent-office-<version>/notifier/AgentOfficeNotifier.app`), then writes `update-feed/prerelease.json` naming it with its real `sha256` and `size`, signed with the test key through the `minisign` crate (a dev-dependency). Its binary is a shell script: `--version` prints the version, `service check` exits `check_exit`, and `service install` appends its argv to a log beside it and exits 0. Nothing in it is code-signed, so these tests always run with the fake `codesign`, `crates/agent-office/tests/fixtures/fake-codesign.sh` (exits `AO_FAKE_CODESIGN_EXIT`, default 0); only the ignored `real_codesign_rejects_adhoc_binary` checks a real code signature. The e2e suite uses committed fixtures under `crates/agent-office/tests/fixtures/feed/`: `available` (a signed `prerelease.json` for `0.1.1-pre.2` and its archive), `none` (no manifest), `bad` (validly signed bytes that aren't JSON) and `bad-signature` (signed by a throwaway key). The ignored test `regenerate_feed_fixtures` writes them; `feed_fixtures_verify_with_test_key` fails when they drift. Their manifests carry URLs for the default `AGENT_OFFICE_REPO` slug, so a change to that slug means running `regenerate_feed_fixtures` again.

**The fake `launchctl`.** `AGENT_OFFICE_TEST_LAUNCHCTL` names one program that stands in for both `launchctl` and `lsregister`: under test hooks the update code uses a `Launchctl` that runs it with argv `launchctl <args>` or `lsregister <args>`, and `crates/agent-office/tests/fixtures/fake-launchctl.sh` appends that argv to `AO_FAKE_LAUNCHCTL_LOG` and exits 0. With test hooks on and the stand-in unset, the swap stops with `swap_failed` before replacing anything, so no test ever runs the real tools.

### D4. Installer

`crates/agent-office/src/update/install.rs`.

**One at a time.** `<home>/update.lock` is taken with a try-lock for the whole run; a second installer refuses with `update_running` rather than waiting. A busy lock is tried again for up to 200 ms first, since a child the process is spawning briefly holds a copy of every open file, so a lock released at that moment still reads as taken. In the service, `installing` is set only once the early refusals below have passed (D2).

**Who runs it.** The service, whenever it is running: Install Now, automatic installs and `agent-office update` all end up there (the CLI asks over the agent socket, D9). Only when the service isn't running does the CLI run steps 1–4 itself, holding `<home>/service.lock` as `service check` does so no service starts under it and writing the store directly (`skipped`, `last_install`), then boot the LaunchAgent job out through `Launchctl` and wait until it is unloaded (errors ignored, as `service install` does), so launchd's KeepAlive can't start the old binary in the gap, write `update-state.json` (step 7's shape), release `service.lock` (the service that install starts takes it), and run the unpacked release's own `bin/agent-office service install`, which is exactly the manual install and also rewrites the plist.

**The CLI's own path (group 5 review, 12/11/2026).** It works only on a home with an installed service: the home exists, `<home>/bin/agent-office --version` reports a version, and the LaunchAgent plist exists and its `AGENT_OFFICE_HOME` is this home. Anything else is refused before the store is opened, the lock is taken or anything is fetched, with `nothing_to_install` "no installed service in this home", recording nothing (it creates no home). A missing plist is refused too, not treated as a first install: the release's `service install` would then make a LaunchAgent for this home, or move the one LaunchAgent from the home it runs on, and the bootout would stop that other home's service; first install is out of scope (D1). Opening the store ends the processes of runs left open and closes those runs, as a service start does (D4 step 8, `service-lifecycle`); when it ended any, the CLI stays alive for the runner's grace so their SIGKILL lands. If the bootout can't run (under test hooks without the `launchctl` stand-in), or `update-state.json` can't be written, the install records `swap_failed` under the lock (the job bootstrapped again in the second case). If the release's `service install` exits non-zero or can't be run, the CLI bootstraps the plist on disk again (best effort; a failure only warns) so a service comes back, and reports `swap_failed` (exit 1). By then it no longer holds the lock, so it writes nothing; `update-state.json` stays, and the next start records `not_applied` when the install failed before writing the new binary, `installed` when after. A failed `service install` is never recorded as `swap_failed`. So the only installer that can meet an unattended run is the service's, under the hold in step 5. Install Now and `POST /updates/install` refuse early, before downloading, in this order: `update_running` (the lock's try-lock fails), `run_open` (the same open-runs function as step 5), then the install's own check (D3; its `fetch_failed`, `bad_signature` or `bad_response` stops it), then `nothing_to_install` when the manifest's version isn't above the installed version (or isn't the `--to` version). The installed version is `<home>/bin/agent-office --version` (any release is newer when that file is missing or reports no version), so a dev service run against the real home can't install an older release over a newer installed one; under test hooks, whose test services have no installed binary, the service compares with its own `VERSION`, and the CLI's own path always reads the installed binary. Every install runs that check, so the archive's URL, `sha256` and `size` come from a manifest verified moments before, never from stored state; it also updates the check state as Check Now does. Step 5 checks the gate again under the hold.

**Its own task.** Every install in the service runs in a task of its own (`tokio::spawn`, as `RunnerHandle::stop` does); Install Now, the agent route and the automatic loop wait on a `oneshot` for its answer, so a caller that gives up (the CLI at 540 s) or is dropped (axum drops a handler whose client went away) doesn't cancel it. The task holds an install guard whose `Drop` clears `hold_new_runs` and `installing` (with `last_install` in the same write, step outcome or `cancelled`) and frees the lock on every path but the restart, which disarms it; so even an aborted task leaves nothing set. `Drop` can't await, so it queues its store write on the store thread (`StoreHandle::queue`) without waiting for it. A caller that gives up doesn't stop the install, which runs on to its outcome (a restart leaves `installing` set by design, D2).

**Deferrals.** The automatic loop checks the D5 gate from stored state (mode, availability, build kind, open runs, last person-made answer) before it calls the installer; a deferral there takes no lock, makes no request, records nothing and sends no event, so the 5-minute re-look doesn't churn the state. An automatic install that passes that gate and is then refused early, or stopped at the step 5 gate, records nothing in `last_install` (its check may still send the check's own event).

**Tools.** Production runs `/usr/bin/codesign` and `/usr/bin/tar` by absolute path and fetches with the `Http` client of D3; it runs no other program. Unit tests use traits (`Http`, `Codesign`, and the existing `Launchctl`) with fakes. CLI and service tests use the stand-ins of D3 (the feed server, the test key, the fake `launchctl`, the fake `codesign`) and the fake release, read only under the test hooks; the CLI's own path builds the same `UpdateConfig`, and runs `launchctl bootout` (and, after a failed release install, `launchctl bootstrap`) through the same `Launchctl`: the real tool, or under test hooks the stand-in, without which it stops with `swap_failed` before the lock is released.

**Outcomes.** Every install records `last_install` `{from, to, outcome, ms}` once it is past the lock, except automatic installs as Deferrals says: `installed`, `not_applied`, `swap_failed`, `cancelled` (the install task was aborted), or the D10 code that stopped it. An early refusal of Install Now or `agent-office update` is one write of `last_install` (`installing` was never set); an install past its early refusals clears `installing` and records `last_install` in one write. `update_running` takes no lock and records nothing. So a failing install sends three `UpdateChanged`: its check's, setting `installing`, and the end; four for `preflight_failed`, which also sets the version aside.

1. **Download:** remove `<home>/updates/<version>/` if present, then fetch the manifest's `url` into `<home>/updates/<version>/<asset>` (120 s limit, HTTPS only, at most `size` bytes). A network error, an HTTP status other than 200, the limit or a body past `size` is `download_failed`.
2. **Verify:** the archive's SHA-256 equals the manifest's `sha256` (`sha2`, else `checksum_mismatch`; a short body fails here too); the `tar -tvzf` listing holds only regular files and directories, every path relative and under `agent-office-<version>/`, none containing `..` (else `bad_archive`, before extracting); extract with `tar -xzf` into an emptied `<home>/updates/<version>/release/`; walk the extracted tree with `symlink_metadata` and refuse any link, any file with more than one hard link (`nlink` above 1), or anything but the one top folder `agent-office-<version>/` (else `bad_archive`); `codesign --verify --strict -R=<signing::AGENT_OFFICE_REQ>` on the binary and `-R=<signing::NOTIFIER_REQ>` on the notifier (else `signature_mismatch`); the new binary's `--version` prints the expected version (else `wrong_version`). The new binary runs only after its signature passed, and both of its runs (here and in step 3) run in `<home>/updates/<version>/check/` with `AGENT_OFFICE_HOME` pointing there. A failure here removes `release/` and `check/`. A failure here or in step 1 (`download_failed`) holds that version back in memory until the next timed check, so automatic mode doesn't download it again every 5 minutes; it isn't set aside for good.
3. **Preflight:** remove `<home>/updates/<version>/check/` if present, `Store::vacuum_into(<home>/updates/<version>/check/agent-office.sqlite)` on the store thread, then `<new> service check --home <that folder>`. A failure (`preflight_failed`) adds the version to `skipped` and stops; an automatic install never tries it again (`agent-office update --to <version>` can).
4. **Record backup:** remove any file of the same name, then `Store::vacuum_into(<home>/backups/agent-office-pre-<version>.sqlite)`; keep the newest 3. On the CLI's own path the CLI holds `service.lock`, so its store connection is the only one. A record only; nothing restores it.
5. **Gate and hold:** set a new runner flag, `hold_new_runs`, separate from `shutting_down` (which ends the candidate loop for good, leaves finishing runs open and changes how processes are signalled). `try_start` checks it where it already checks `shutting_down` and returns a hold-back with a recheck; clearing it wakes the candidate loop. Then copy the slots while holding the runs map lock, let it go, and take each slot's lock in turn, as `shutdown()` does, and check the gate (D5). A run is open when the runs map isn't empty (a run `try_start` has slotted but not yet recorded counts) or `Store::open_runs()` returns any; the store read matters because `/test-hooks/open-run` opens runs with `open_bare_run`, which never touches the map. `try_start` checks the flag again under the map lock. If the gate fails, clear the hold and stop (`run_open`, or for an automatic install, look again later). From here no unattended run can start.
6. **Swap:** swap the notifier first, with `launchd::install_notifier`, and register it again through `Launchctl::register_app`; then write `<home>/update-state.json` `{from, to, started_ms, auto}`; then, last, write the new binary over `<home>/bin/agent-office` with `paths::write_atomic` (mode 0755; a temp file in the same folder renamed into place, and the running process keeps its open copy), so a failure leaves the old binary in place. If the binary write fails, remove `update-state.json` again. The plugin is not touched here: the running (old) service would write its own embedded plugin and `VERSION`, not the new one's. If a step fails part-way, record `swap_failed`, clear the hold and `installing`, and keep running; the next start runs whatever is on disk (fail forward). A failed or timed-out `lsregister -f` (30 s limit) only warns, as in `service install`. Outside test hooks, the swap is refused with `swap_failed` before anything is replaced when the service isn't running as `<home>/bin/agent-office` (canonicalised), since nothing would start the new binary (`swap_refused_when_not_running_as_installed_binary`). The swap has no await inside, so an aborted install task can't stop it part-way.
7. **Restart:** leave through the service's normal shutdown path (the one a signal takes). `service::run` returns `Result<Stopped, Error>` instead of `Result<(), Error>`, here `Ok(Stopped::UpdateRestart)`, and `run_foreground` in `cli/service.rs` turns that into exit code 75 (a signal still gives 0, an error 1); launchd's KeepAlive starts the new binary within its 10 s throttle. `installing` stays set until the next start. This path can't re-bootstrap its own job, so it never rewrites the plist (D7).
8. **At every start** (`update/start.rs`, called from `service/mod.rs`):
   - On the store thread, right after open runs are closed and before any request, the sweeper or any other reader: clear `installing`; then, if `update-state.json` exists, record `installed` when this build's `VERSION` is its `to`, else `not_applied`, and delete the file. A missing or garbled file records nothing and is deleted. `updates/` keeps the newest 2 version folders.
   - After the notifier starts: post the D8 notice for an automatic install that just succeeded; compare the plist (D7); run the integration check below in the background (serving doesn't wait); start the checker task (D3) and the automatic loop (D5).
   - **Integration check.** It runs only when (a) the running executable, canonicalised, is `<home>/bin/agent-office` canonicalised, so dev `service run`s and test services started from `target/` never touch an installed integration, and (b) `host::integration_version(home)` is `Some(v)` with `v` other than `VERSION`. Then it runs `host::write_integration(home)` and `host::refresh_integration` with the service's `PATH`, logging any warnings: only the new binary carries the new plugin. `host::integration_version(home) -> Option<String>` (None when not installed) is a plain function in `host/mod.rs` that calls `claude_code::plugin::installed_version(home)`, which reads `version` from `<home>/claude-plugin/plugin/.claude-plugin/plugin.json`. Nothing outside `src/host/` may contain the text "claude" in any case, and `host/mod.rs` names the binding only through `claude_code::` paths (`crates/agent-office/tests/seam.rs`), so the update code says "integration" throughout.

A crash-looping new build is not rolled back. Recovery is installing a newer release by hand ([`docs/operations.md`](../../../docs/operations.md)).

### D5. Quiet Moments

The gate, one function in `update/auto.rs` used by every caller (checked under the hold, D4 step 5):

- **Automatic install** (checked from stored state before the installer is called, D4 Deferrals): mode is `auto`; a version is available and not held back; the running build isn't a dev build; no unattended run is open (the store or the runs map, as in D4 step 5); and no person-made answer has been made in the last 10 minutes (`Store::last_person_answer_ms`). Otherwise it looks again every 5 minutes, recording nothing.
- **Install Now and `agent-office update`:** only no unattended run open (`run_open` otherwise), since someone asked (planner's call; `agent-office update` can be run by an agent too, plan question Q6).

Open `wait` connections are fine: they reconnect within 30 s, and answers are kept in the database.

**Testing.** The gate and the automatic loop take their inputs (mode, availability, build kind, open runs, last answer time, now) through a small trait, so `auto_install_waits_for_open_run` and `auto_gate_waits_ten_quiet_minutes` run in-process with a paused clock and a fake installer. Every test service is a dev build, so out of process only `auto_install_skips_dev_build` can run, with the D3 timings.

### D6. Browser

- Routes (the paired session and `X-Agent-Office: 1`, like every other route; snake_case fields as `browser-api` requires): `GET /api/updates` → `{version, dev, mode, channel, channel_picked, last_check_ms, last_error, latest: {version, url} | null, available, installing, last_install, plist_outdated}`, where `last_error` is `{code, detail} | null`, `installing` is `{to, started_ms} | null` and `last_install` is `{from, to, outcome, ms} | null`; `POST /api/updates/settings` `{mode?, channel?}` (bad values or unknown fields: 422 `invalid_data`); `POST /api/updates/check` (answers with the same shape as the GET, error included); `POST /api/updates/install` (202 once the early refusals have passed and `installing` is set; before that, in order, 409 `update_running`, 409 `run_open`, the install's check as 500 `fetch_failed`, 422 `bad_signature` or 422 `bad_response`, then 409 `nothing_to_install`). Handlers in `service/browser_api.rs`. As built (group 6): settings and check answer the GET's shape; check and install take `{}` or no body (any field is 422 `invalid_data`; the browser never names a version); install's 202 body is `{to}`, and the install runs on in its own task, its progress shown by `update_changed` and the GET (`installing`, then `last_install`, or the service restarts).
- Event `update_changed` over `/api/events`; the UI reloads `/api/updates`.
- **Web files.** `web/src/types.ts`: an `Updates` type and `{ type: 'update_changed' }` in the `Event` union. `web/src/live.ts`: `useUpdates()`, like `useSettings()`, reading `/api/updates` again on `update_changed`. `web/src/api.ts`: the three POST calls. `web/src/router.ts`: `/settings/updates` (name `settings-updates`) shows the Settings view scrolled to its Updates section without moving focus.
- **Settings › Updates** (`web/src/views/Settings.vue`): "Version <v>" (with "development build" for a dev build); Channel, a two-button group Stable / Prerelease; Updates, a three-choice radio group Off / Notify / Install Automatically, with one line of help each; "Last checked <relative time>" or the error; Check Now; when available, "<version> is available", a release link, and Install Now. While installing: "Installing <version>…" and the buttons marked `aria-disabled="true"` and ignoring presses (not the `disabled` attribute, which would drop focus from a focused button); the page reconnects on its own when the service comes back.
- **Last Install line** (owner, 12/11/2026): always shown in Settings › Updates, in a polite live region (`role="status"`) that always takes its space, so nothing below it moves; never a toast. It reads "Last install: none yet", or "Last install, <relative time>: " then, by outcome (`{to}` reads "the update" when `to` is null):

  | Outcome | Text |
  |---|---|
  | `installed` | Updated from {from} to {to}. |
  | `not_applied` | Restarted, but {to} didn't take over. Still on {version}. |
  | `swap_failed` | Couldn't put {to} in place. Still on {from}. Try Install Now again. |
  | `fetch_failed`, `download_failed` | Couldn't download {to}. Try again later. |
  | `checksum_mismatch`, `bad_archive`, `signature_mismatch`, `wrong_version`, `bad_signature` | {to} failed its download checks ({why}). Not installed. It will be tried again after the next check. |
  | `preflight_failed` | {to} couldn't open a copy of your database. Not installed, and it won't be tried automatically again. To try anyway, run `agent-office update --to {to}`. |
  | `run_open` | {to} wasn't installed because an unattended run started. Try again when it ends. |
  | `cancelled` and any other code | Install of {to} stopped ({code}). |

  `{why}` in plain words (planner's wording): `checksum_mismatch` "the download didn't match its checksum", `bad_archive` "the archive held unexpected files", `signature_mismatch` "its code signature didn't match", `wrong_version` "it reported a different version", `bad_signature` "the update list's signature didn't check out". `{version}` is the running version.
- **Header notice:** inline in `web/src/App.vue`'s header, using `useUpdates()`: when `available` and mode isn't Off, a compact "Update <version>" link to `/settings/updates`. It appears without moving focus or scrolling (the hard rule).
- Turning on Install Automatically needs no native dialog: it can only install a release signed with the pinned certificate.

### D7. `PATH` in the Plist

`launchd::render_plist` gains a `path` argument and adds `PATH` to `EnvironmentVariables`: install passes the `PATH` `service install` was run with, or `/usr/bin:/bin:/usr/sbin:/sbin` without one. That's how the service finds the agent host's program (the updater runs no program from `PATH`). At start, only for the installed binary (the same test as D4 step 8 (a)), the service renders the plist with its own `PATH` (which launchd took from the plist) and compares it with the file on disk; when they differ, or the plist lacks `PATH`, it sets `plist_outdated` (in memory, shown in Settings as "Run agent-office service install to finish updating") rather than fixing it. Unlike `last_error`, no check clears it. The comparison is a pure function in `launchd.rs`.

### D8. Notifications

The helper (`macos/notifier/main.swift`) today knows one verb, `post <page-id> <title>`, with the "Waiting on you" title built in, and a click runs `agent-office open <page-id>`. It gains a second verb, `post-update <title> <body>`, which posts with the given title and body and marks the notification as an update; a click on one runs `agent-office open --updates` (same CLI and home rules as today), which opens `/settings/updates`. Any other first argument still exits 2.

`service/notify.rs`: the `Notifier` trait gains `post_update(&self, title: &str, body: &str)`. `AppNotifier` runs the helper with argv `post-update <title> <body>`, never through a shell, with the same time limit and exit-code logging (logs say `update` and the version, never other text); `NoNotifier` drops it with the same one warning. The `AGENT_OFFICE_NOTIFIER` stand-in under test hooks records both verbs (the fake already logs any argv). What to post is decided in `update/notice.rs`:

- Notify mode, or auto mode on a dev build (which never installs on its own): "Update available", body "Agent Office <version>", once per version (`notified_version`).
- Automatic install: title "Agent Office updated", body the version, after a successful restart; "Update held back", body "<version> failed its check", when a preflight fails.

The helper ships in the same signed tarball as the binary, and D4 swaps both before the restart, so any build that posts update notices runs beside a helper that knows the verb.

### D9. CLI

`agent-office update [--check] [--channel stable|prerelease] [--to <version>]` in `cli/update.rs`. With the service running, the CLI sends the request over the agent socket. The agent routes are plural like the others (`/pages`, `/answers/claim`, `/pair-codes`), in `service/agent_api.rs`:

- `POST /updates/check` runs a check and answers `{version, latest, available}`, `latest` shaped as in `GET /api/updates` (`{version, url} | null`).
- `POST /updates/settings` takes only `{channel}`; any other field, `mode` included, is 422 `invalid_data`. Agents can't change the mode, which only the browser sets.
- `POST /updates/install` `{to?}` runs D4 steps 1–5 before it answers, so verify and preflight failures reach the CLI: a refusal or failure as `{code, detail}` (D10), or `{restarting: <to>}`. The CLI allows it 540 s, above the 500 s its steps' limits add up to (installed `--version` 10, manifest and signature 30 each, archive 120, three `tar` runs 60 each, two `codesign` checks 30 each, new `--version` 10, preflight 60), so running out means the service stopped answering (exit 4; an install still running goes on). `--check` allows 70 s (two 30 s fetches). Only after `restarting` does the CLI wait up to 60 s (`AGENT_OFFICE_TEST_UPDATE_WAIT_MS` in debug builds under test hooks only) for `/ping` to answer with the new version, then print the outcome; no answer in time is `restart_timeout`, naming the version it waited for. With the service stopped, the CLI does the work itself (D4) and prints the outcome once the release's `service install` exits 0; the new service records `last_install` when it starts (`installed`, or `not_applied`). The stopped path refuses a home without an installed service with `nothing_to_install` (D4), `--check` included. `--check` there prints the installed binary's version as `version`.

`--check` runs a check and prints `{version, latest, available}`; with no flag it installs the available release; `--check` with `--to` is a usage error (exit 2); `--to <version>` installs that release even when a failed preflight put it in `skipped`, but only when the channel's manifest names it (the feed holds one release per channel), and never one at or below the installed version (as D4 decides it, never from the CLI's own build), either of which is refused as `nothing_to_install`. `--channel` stores the channel before anything else runs. Prints one JSON line with the outcome; errors go to stderr as `{code, detail}` with the D10 exit code.

`agent-office open --updates` (`cli/open.rs`) opens `http://127.0.0.1:<port>/settings/updates#pair=<code>`; it can't be given with a page id (exit 2).

### D10. Error Codes

`ao_core::Error` has a fixed, exhaustive `code` and `status_for` (`crates/ao-core/src/error.rs`, `service/agent_api.rs`) shared by the store and every route; installer failures aren't store errors. So they get their own type, `update::UpdateError` in `crates/agent-office/src/update/error.rs`, with a `Core(ao_core::Error)` variant for store errors (whose status and code stay `status_for`'s) and one variant per code below. It has `code()`, `status()` and `exit_code()`, answers with the same `{code, detail}` body and logs codes only, like `ApiError`. `run_open` already exists as `ao_core::Error::RunOpen` and is reused through `Core`. State conflicts are 409; a release a guard refused is 422 (the request was fine, the release can't be installed); a tool that failed is 500. Exit codes follow `cli/mod.rs`: 3 for a refusal (4xx), 1 for a failure (5xx), 4 when the service didn't answer.

| Code | HTTP | CLI Exit | Where |
|---|---|---|---|
| `run_open` | 409 | 3 | Gate (D4 step 5; existing `ao_core::Error::RunOpen`) |
| `update_running` | 409 | 3 | Lock (D4) |
| `nothing_to_install` | 409 | 3 | Nothing available, or `--to` at or below the installed version (D9) |
| `invalid_data` | 422 | 3 | Bad settings body (existing `ao_core::Error::InvalidData`) |
| `bad_signature` | 422 | 3 | The install's check: no built-in key verifies the manifest (D3) |
| `bad_response` | 422 | 3 | The install's check: the signed bytes aren't a valid manifest (D3) |
| `checksum_mismatch` | 422 | 3 | Verify (D4 step 2) |
| `bad_archive` | 422 | 3 | Verify (D4 step 2) |
| `signature_mismatch` | 422 | 3 | Verify (D4 step 2) |
| `wrong_version` | 422 | 3 | Verify (D4 step 2) |
| `preflight_failed` | 422 | 3 | Preflight (D4 step 3) |
| `fetch_failed` | 500 | 1 | The install's check: the manifest or its signature couldn't be fetched (D3) |
| `download_failed` | 500 | 1 | Download (D4 step 1) |
| `swap_failed` | 500 | 1 | Swap (D4 step 6) |
| `restart_timeout` | — | 4 | CLI only: no `/ping` with the new version in time (D9) |

A timed check or Check Now keeps `fetch_failed`, `bad_signature` and `bad_response` in `last_error` and never fails its route (D3); only an install's check turns them into route errors. `cancelled`, `installed` and `not_applied` are `last_install` outcomes only; `swap_failed` is both an outcome and the install routes' error.

### D11. Release Feed in CI

The feed is rebuilt by its own job, `feed`, in `.github/workflows/release.yml`: `needs: release`, on a fresh `macos-15` runner with no build, under `concurrency: {group: update-feed, cancel-in-progress: false}`, in the `release` environment when Q7 is yes (otherwise with repo secrets, as the `release` job uses today). It runs whenever the `release` job succeeded and its guard either published or reported a re-run of a release already out on the same commit (a new guard output, `released=true`, written in both cases), so a failed feed upload is repaired by re-running the workflow. Only this job's step is given `UPDATE_SIGNING_KEY` and `UPDATE_SIGNING_KEY_PASSWORD`. The job runs `scripts/release/feed.sh`, which rebuilds both manifests from what is published, so it is idempotent and repairs a stale feed:

1. Refuse to run when `GITHUB_REPOSITORY` differs from `AGENT_OFFICE_REPO` (set once at the top of the workflow, and the same value the build bakes in, D3).
2. List the published (not draft) releases tagged `v` followed by GitVersion's shapes, `X.Y.Z` or `X.Y.Z-pre.N`; the script compares those by semver rules itself. `stable.json` names the newest stable release; `prerelease.json` names the newest release of either kind, so the Prerelease channel never trails Stable. For each, download the tarball asset and take its `sha256` and `size` from the bytes; `published_ms` is the release's publish time, so a rebuild of an unchanged feed gives the same bytes. With no stable release yet, no `stable.json` is written.
3. Skip a manifest whose bytes equal the published one when the published signature still verifies; otherwise sign it with `minisign` from Homebrew, which makes an Ed25519 (classic minisign) signature since the key is Ed25519, with the secret key written to a `0600` file under `RUNNER_TEMP` and removed on exit (and by an `always()` cleanup step).
4. Verify each new signature with `minisign -V` against each key in the committed `macos/signing/update-keys.pub` in turn, passing when any verifies; a failure stops the job before uploading.
5. Create the `update-feed` release (prerelease, not latest, with a note that it holds update manifests) if it doesn't exist, then upload each changed `.json` and its `.minisig` with `gh release upload --clobber`.

`scripts/release/prune.sh` only ever considers prereleases whose tag is `v` followed by a version, so `update-feed` is never deleted, whatever its age. The feed job uses the workflow's `GH_TOKEN`, as publishing does; nothing on a Mac running Agent Office uses `gh` or a token. `scripts/release/test.sh` covers the rebuild, the version comparison, skipping unchanged manifests, verifying before uploading, the repo check, and pruning, with its fake `gh` and a fake `minisign`.

## Planner's Calls

Decisions this design makes that the owner didn't state; the plan page asks about the ones marked Q.

- Q4: automatic installs run at any quiet moment (no open run, no answer for 10 minutes), not only overnight (D5).
- Q5: turning on Install Automatically needs no native macOS confirmation, unlike unattended reopen (D6).
- Q6: an agent can start an install with `agent-office update` (signed releases only, same guards); agents can't change the mode (D9).
- Q7 (recommended yes): the update signing secret and the code-signing secrets live in a GitHub environment, `release`, whose deployment rules allow only `main` and `v*` tags, and a tag ruleset limits who can push `v*` tags; set up in task 0.3 (Risks).
- Install Now and `agent-office update` skip the 10-minute answer window, since someone asked (see Q6) (D5).
- Timings: first check 2 minutes after start, then every 6 hours; re-look every 5 minutes (D3, D5).
- Kept as a record: the newest 3 database copies and 2 downloaded versions (D4).
- A dev build is never replaced automatically; it gets the notice (D5).
- A channel not yet picked follows the running build (D2).

**Coordinator's calls, 12/11/2026** (following the owner's redesign in D1):

- The feed: the fixed `update-feed` release, one signed manifest per channel, the signature checked before parsing, the URL rule, no GitHub API calls, and the manifest's `sha256` as the one checked (D3).
- HTTP through `reqwest` with rustls and the platform verifier, HTTPS only, proxies from the environment or macOS's manual settings (`system-proxy`), 30 s and 120 s limits, the archive capped at the manifest's `size` (D3).
- Public keys committed in `macos/signing/update-keys.pub` (up to two, for rotation) and built in; the secret only in Actions secrets and the owner's offline backup (D3).
- CI rebuilds both manifests from the published releases in a separate `feed` job that alone holds the signing secret, verifies before uploading, and never lets the Prerelease channel trail Stable; pruning never deletes `update-feed` (D11).
- The automatic loop checks its gate from stored state before calling the installer; `installing` is set only after the early refusals (D4).
- Under test hooks an unset feed or `codesign` stand-in fails closed (D3).
- Error codes `fetch_failed` and `bad_signature` in place of `gh_missing` and `gh_failed` (D10).
- Tests through an `Http` trait, a local feed server and a committed test key accepted only under test hooks (D3).

**Planner's calls, 12/11/2026:**

- A 404 for a channel's manifest means nothing is published on it yet, not an error (D3).
- Every install runs its own check first, so it never installs from stored manifest data; `--to` can only install the version the channel's manifest names (D4, D9).
- Size limits: manifest and signature 64 KiB each; a manifest's `size` at most 256 MiB (D3).
- The plain words for each failed download check in the Last Install line, and "the update" when no version is known (D6).

## Global Constraints

- Check interval 6 h; first check 2 min after start; quiet window 10 min; re-look 5 min; manifest and signature fetch limit 30 s each; download limit 120 s; CLI install request 540 s; CLI check request 70 s; restart wait 60 s; backups kept 3; staged versions kept 2; child processes: `--version` 10 s (installed or new), each `codesign` check 30 s, each `lsregister -f` 30 s (a timeout only warns), each `tar` listing or unpacking 60 s, the preflight's `service check` 60 s, each killed at its limit, a timeout failing as its step does (`wrong_version`, `signature_mismatch`, `bad_archive`, `preflight_failed`); exit code 75 for an update restart.
- HTTPS only, redirects included; no GitHub API calls; manifest and signature bodies at most 64 KiB; the archive at most the manifest's `size`.
- Test-hook overrides (debug builds with `AGENT_OFFICE_TEST_HOOKS=1` only): `AGENT_OFFICE_UPDATE_FIRST_CHECK_MS`, `AGENT_OFFICE_UPDATE_CHECK_MS`, `AGENT_OFFICE_UPDATE_RELOOK_MS`, `AGENT_OFFICE_UPDATE_FETCH_MS`, `AGENT_OFFICE_UPDATE_DOWNLOAD_MS`, `AGENT_OFFICE_TEST_FEED_URL`, `AGENT_OFFICE_TEST_UPDATE_PUBKEY`, `AGENT_OFFICE_TEST_CODESIGN`, `AGENT_OFFICE_TEST_LAUNCHCTL`; the CLI's `AGENT_OFFICE_TEST_UPDATE_WAIT_MS` (debug builds under test hooks, like the rest). A release build trusts only the keys in `macos/signing/update-keys.pub`; under test hooks, an unset feed or `codesign` stand-in fails closed without reaching anything real.
- Repo slug from the build constant `AGENT_OFFICE_REPO` (the public repo); architecture asset `aarch64-apple-darwin`.
- The update signing secret never appears in the repo, a log, a page or chat. No local paths on pages or in the UI (the Settings section shows versions and links only). Stored and logged error details never carry a URL query.

## Interfaces

| Group | Consumes | Produces |
|---|---|---|
| 1 Store | migrations | `0009_updates.sql`, `ao_core::updates` (`Store` methods taking `prerelease_build`), `Store::last_person_answer_ms`, `Store::vacuum_into`, `Event::UpdateChanged` (no fields) |
| 2 Check | `version::VERSION`, store, `semver`, `reqwest`, `minisign-verify`, `macos/signing/update-keys.pub` | `update::config::UpdateConfig`, `update::http` (`Http` and its `reqwest` client), `update::manifest` (keys, signature, rules), `update::check`, checker task, feed server, test key, feed fixtures, `fake_release`, fake `codesign` and `launchctl` |
| 3 Verify and preflight | `signing`, `service check`, `sha2`, `update::http` | `update::error::UpdateError` (D10) and the outcome constants `update::error::outcome::{INSTALLED, NOT_APPLIED, SWAP_FAILED, CANCELLED}`, `update::install::{download, verify, preflight, backup}`, `Installer::prepare` returning `Prepared`, `InstallGuard` (`finish`, `disarm`), `Caller`, `Request`, `Codesign`/`ProgramCodesign`, `HeldBack`, `Checker::check_and_record`, `update.lock`, `installing` set and cleared |
| 4 Swap and restart | `host::write_integration`, `host::refresh_integration`, new `host::integration_version` (met by `claude_code::plugin::installed_version`), `launchd::install_notifier`, `Launchctl::register_app`, the runner's hold | `update::install::run`, `update::start` (start-up steps), `update::auto` (gate and loop), `render_plist(home, logs, path)`, `plist_outdated`, `hold_new_runs`, `service::run` → `Stopped`, exit 75, the install task and its guard, agent routes `POST /updates/check`, `/updates/settings`, `/updates/install`, browser `GET /api/updates` |
| 5 CLI | 2–4 | `agent-office update` (`cli/update.rs`) |
| 6 Browser API | 1–4 | `POST /api/updates/settings`, `/api/updates/check`, `/api/updates/install`, `update_changed` on `/api/events` |
| 7 UI | 6 | `Updates` type, `useUpdates`, `/settings/updates`, Settings › Updates with the Last Install line, header notice, e2e `startFeed` and `updateEnv` |
| 8 Notifications | 1–4, `notify` | `Notifier::post_update`, helper verb `post-update`, `agent-office open --updates`, `update::notice` |
| 9 Release feed | `release.yml`, `guard.sh`, `prune.sh`, `update-keys.pub`, the `release` environment's secrets | `scripts/release/feed.sh`, the `feed` job, the guard's `released` output, `prune.sh` sparing `update-feed`, tests in `scripts/release/test.sh` |

## Review Focus

- No path where an unsigned, mismatched or failed-preflight build is swapped in, or where manifest bytes are parsed before their signature is checked.
- No release build can trust the test key or fetch over plain HTTP.
- No unattended run can open between the gate and the restart; the hold and `installing` are cleared on every path that doesn't restart.
- The lock refuses a second installer; a retry of the same version starts clean.
- Tarball extraction can't write outside its folder (no links, no absolute or `..` paths).
- Restart: the new service clears `installing` and records the outcome exactly once; a missing or garbled `update-state.json` does nothing harmful.
- A dev or test service never rewrites an installed integration or reports an outdated plist.
- CI never uploads a manifest it hasn't verified, never leaves the secret key on disk, gives the secret to no job but `feed`, and never deletes `update-feed`; a re-run rebuilds the same feed.
- Under test hooks, nothing reaches the real feed, `codesign` or `launchctl`.

## Risks / Trade-offs

- **One secrets store holds both keys.** The update signing key and the code-signing certificate are both secrets of the public repo, so a leak of those secrets defeats both checks. To narrow that, both live in the `release` environment, usable only by runs on `main` or a `v*` tag, and a tag ruleset limits who can push `v*` tags (Q7), so a pull request or another branch can't reach them. Two keys still guard against a mistake in either one alone, and rotation is a second key in `update-keys.pub` shipped in a release before the old one is dropped.
- **A lost signing key** stops updates for installed builds. The owner's offline backup is the recovery; without it, each Mac installs a release carrying a new key by hand.
- **An old signed manifest** replayed by a cache or an attacker can only hide an update: nothing at or below the running version is ever offered, so it can't downgrade.
- **The upload window.** A check that lands while CI is replacing a manifest and its signature may see `bad_signature` or nothing once; the next check corrects it, and no install follows a failed check.
- **Some proxy setups aren't supported.** Environment proxies and macOS's manual proxy settings work; proxy auto-configuration (PAC), auto-discovery, the bypass list and proxies that need a sign-in don't, so such a Mac fails with `fetch_failed`.
- **A bad release that passes every guard** leaves a broken service until a fix is released and installed by hand. The guards (manifest signature, checksum, code signature, version, migration on a real copy) make this narrow.
- **SIGTERM during the swap.** The swap runs on the install task without yielding, but a signal still ends `serve`, and the runtime's 1 s `shutdown_timeout` can stop the process while `install_notifier` is between its renames, leaving the notifier aside under a temp name and the old binary in place. The next start runs the old binary with `update-state.json` absent or naming `to`, so it records `not_applied` or nothing; a reinstall or the next update puts the notifier back. The window is a few file renames.
- **The service restarts under open agent sessions.** Hooks and `wait` tolerate it today (30 s reconnect); the quiet gate avoids the busy moments.

## Assumptions

- Release asset URLs on the public repo answer without a sign-in and serve a replaced asset within minutes. Checked live in group 11.
- `minisign-verify` accepts the signatures the `minisign` tool makes by default (prehashed). Checked in task 9.1.
- `minisign` signs in CI without a terminal, reading the key's password from standard input. Proved with a throwaway key in task 9.1 before the workflow step is written; if it can't, the step uses `rsign2` and this line is updated.
- `VACUUM INTO` on the store's own connection, run on the store thread between other store calls, gives a consistent copy without blocking the service for long (the database is small).

## Baseline

Run 12/11/2026 on the branch at main 042abe6 (task 0.2): every Acceptance Command passed (cargo test, 286 web unit tests, 215 e2e tests, release script tests, link check, `openspec validate --all --strict` 18 of 18). No pre-existing failures. `main` has since moved to 35709af (a docs-only PR, no overlap).

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 | Fresh plan reviewer (general-purpose subagent) | 7 material, 10 minor across both changes: race between the run gate and the restart; GitVersion repeating versions under its own prerelease tags; docs filter skipping plugin-only merges; CI keychain steps unproven before merge; retries of one version failing; CLI tests not writable as written; planner's calls not marked | All applied: runner hold under the gate, service runs every install (CLI delegates), re-run vs repeated-version guard, paths re-include for plugin/, keychain steps and a local signing proof in 0.4, clean retries, test-hook stand-ins, Planner's Calls sections; minors applied |
| 2 | Same reviewer, confirmation pass | 2 material (reusing the shutdown flag as the run hold; the agent install route undefined and the CLI wait too short), 5 minor | Separate `hold_new_runs` flag and a locked gate; `/update/install` runs steps 1–5 before answering, CLI 300 s then 60 s; tag re-run compares the tag's commit; agents limited to channel, Q6 added; keychain list saved and restored; test wait override |
| 3 | Same reviewer, confirmation pass | 0 material, 3 minor (gate lock wording, a test that wouldn't fail first, a leftover phrase) — "No further material findings" | Minors applied |
| 4 | Drift review vs main 042abe6 (12/11/2026) | 7 material, 11 minor | Plan Corrections (12/11/2026) 1–16 folded in: snake_case fields; stored `installing`; version argument; guarded start-up integration check through `host::integration_version`; test-hook timings and the fake `gh`; `post-update` helper verb and `/settings/updates`; MODIFIED deltas for every spec in force this change contradicts (schema 9 included); real test files and names; `UpdateError` with a code, status and exit table; plural agent routes; exit 75 through `Stopped`; real web files; dependencies; full docs list |
| 5 | Fresh plan reviewer, 12/11/2026 | 8 material, 7 minor | Installs run in their own task behind a drop guard (cancelled callers leave no hold or `installing`); the gate reads `Store::open_runs()` and the runs map; `Store::last_person_answer_ms` (person-made only) and `Store::vacuum_into` in group 1; `GET /api/updates` moved to group 4; "Update available" also in auto mode on a dev build; one `launchctl`/`lsregister` stand-in; `fake_release` helper; refusal order and a check first; one write for clearing `installing` and `last_install`; MODIFIED deltas restored to the text in force and only appended to (Browser Routes and Start-Up Order are at 493 and 495 of the 500-character limit, so they keep their text and gain scenarios, with the new rules in `self-update`); group 5 at T3; notifier swapped before the binary; fake host program on a closed `PATH`; release link prefix; deferred automatic installs record nothing |
| 6 | Same reviewer, confirmation pass | 0 material, 2 minor — No further material findings | Minors applied: the cancelled-caller test now expects the install to run on, only an aborted task clears the hold and `installing` (the guard's `Drop` queues its write without waiting); an automatic install stopped at the step 5 gate records no outcome |
| 7 | Owner redesign of delivery, 12/11/2026 | Delivery reversed by the owner (no `gh`; one public repo; signed minisign manifest feed; `reqwest`); Last Install line added | D1 records the owner's choices and the reversal of the 12/6 `gh` row; D3 rewritten around the signed `update-feed` manifests, `reqwest` with rustls and the platform verifier, built-in keys, the local feed server and a test key accepted only under test hooks; D4 runs a check in every install and downloads over HTTPS capped at the manifest's `size`; D6 gains the Last Install line; D7 drops `gh`; D10 swaps `gh_missing` and `gh_failed` for `fetch_failed` and `bad_signature`; new D11 for the CI feed step and pruning; token wording and the `gh auth token` assumption removed; new task group 9 (Release Feed, T3) and an owner's-yes key step in group 0; specs updated, with a `release-delivery` delta |
| 8 | Fresh plan reviewer, 12/11/2026 | 6 material, 11 minor | Material: the feed moved to its own `feed` job that rebuilds both manifests from the published releases (idempotent, runs on a re-run, alone holds the secret); secrets in a `release` environment limited to `main` and `v*` tags plus a tag ruleset (task 0.3, Q7, Risks); under test hooks an unset feed or `codesign` stand-in fails closed (`test_hooks_without_feed_make_no_request`); the automatic loop gates on stored state before the installer, `installing` is set after the early refusals, and the event counts are fixed; the real HTTP client's caps and time limits tested in `tests/update_http.rs`; `system-proxy` on, with the remaining proxy gaps named. Minor: `update-state.json` written before the binary and removed if that write fails; `service.lock` released before the release's `service install`; the binary written with `paths::write_atomic`; the extracted tree walked for links, hard links and one top folder; installs compare with the installed binary outside test hooks; `feed.sh` accepts any key in the file and checks the repo, `AGENT_OFFICE_REPO` added in task 2.3; task reference 11.3; the install route's check errors listed; `aria-disabled` on the buttons; "2 minutes after start"; tests for a garbled `update-state.json` and `--channel` |
| 9 | Same reviewer, confirmation pass | 0 material, 1 minor (D11 named the `release` environment unconditionally) — "No further material findings" | D11 says "when Q7 is yes" |
