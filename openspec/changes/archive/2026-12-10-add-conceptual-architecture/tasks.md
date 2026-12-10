# Tasks: Concept-First Architecture Docs

## 1. Remove TL;DR Headings (Tier T0)

- [x] 1.1 For each of the 17 living docs below, remove the `## TL;DR` heading and its section (D9). The five docs that keep one turn their TL;DR into a short plain summary paragraph with no heading: `docs/roadmap.md`, `docs/architecture/README.md`, `docs/guide.md`, `docs/operations.md`, and `concepts.md` once it exists. The others start straight in, with at most one plain sentence saying what the doc covers. A fact found only in a TL;DR moves into the right section of the body.
  - Files: `README.md`, `AGENTS.md`, `docs/architecture/{README,runtime,storage,flows,security}.md`, `docs/decisions/README.md`, `docs/decisions/0001-wake-idle-session.md`, `docs/development.md`, `docs/guide.md`, `docs/operations.md`, `docs/roadmap.md`, `docs/reference/{it-backend-and-data,it-browser-and-security,it-service-cli-and-agents,it-ux}.md`.
  - In `AGENTS.md`, the archive step says "the roadmap summary".
  - In `docs/architecture/README.md`, the TL;DR's page map table and its line saying requirements live in `openspec/specs/` move under a new `## Pages in This Folder` section right after the summary paragraph. Task 4.1 adds the reading order there.
  - Test: `grep -rnE '^#+ *TL;?DR' README.md AGENTS.md CLAUDE.md DESIGN.md docs openspec/specs` prints nothing. The group report lists each removed TL;DR fact and where it now lives.
- [x] 1.2 Group gate: `sh scripts/docs/check-links.sh` exits 0. The `docs/reference/` edits change no description of It beyond the heading removal.
  - Result (12/10/2026): the TL;DR heading grep prints nothing, `check-links.sh` exits 0 with no broken links, `scripts/docs/test.sh` passes, and `cargo test -p agent-office --test plugin_files` passes (17 tests). In `docs/reference/` three TL;DRs were already covered by their bodies; the browser reference's one TL;DR-only fact (clicks stay in the browser until the backend confirms them) moved into its outbox bullet.

## 2. Concepts Page (Tier T1; parallel with group 3, shared gate 3.3)

- [x] 2.1 `docs/architecture/concepts.md` has these sections:
  - A summary paragraph.
  - `## Roles`, using the Interfaces vocabulary.
  - `## Contracts`:
    - Agent to Office Service, through the Agent Client on the Agent Channel.
    - Agent Host to Office Service: lifecycle signals, and in-turn delivery by claim, write, then ack.
    - Office Service to Agent Host: the liveness question and headless resume.
    - Owner UI to Office Service, on the Owner Channel: pairing, reads stamped with a position, person-made answers tied to a version with a client id, and subscribe.
    - Office Service to Platform.
  - `## Rules That Hold Everywhere`:
    - Delivery is at least once and fenced by claim tokens.
    - A claim that lapses returns the answer to held.
    - A write commits before its change goes out.
    - Changes say "read again" and carry a position.
    - Subscribe first, then read.
    - An answer is bound to the version it answers.
    - Only person-made answers count for Waiting on You or start a reopen.
    - A reopen needs two keys: owner consent given outside the browser, and a page version that asked for it.
    - The Agent Channel is owner-only, with a secret that changes on every start.
    - The pairing code never appears where another local process or the server log could read it.
    - A reopen never runs while the session is open elsewhere (decision 0001).
    - Logs never hold page content, titles or secrets.
    - Agents run as the owner and are trusted. Person-made answers and the two keys guard against accidents and other users, not against a hostile agent (added at the group 2 review, 12/10/2026).
  - `## Flows`: publish, owner answers, answer reaches the agent (the turn is running, the session is open but idle, the session is closed), unattended reopen, pairing. These are short and link to `flows.md` for the as-built steps.
  - Links to the two component contracts (`bindings/agent-host/README.md`, `bindings/platform/README.md`) where the Roles section names Agent Host and Platform.
  - `## Glossary`: neutral terms, "agent provider" listed as another name for agent host, model providers out of scope (D2), and a link to the binding pages.
  - The two diagrams from D6.
  - Test: both neutral-word commands from Global Constraints print nothing for `concepts.md`. Each rule names, in the group report, the code file that enforces it today (the report only, not the page).
- [x] 2.2 `docs/architecture/bindings/agent-host/README.md` and `docs/architecture/bindings/platform/README.md` (D1, D3). Each has:
  - one opening sentence naming the component
  - `## What It Must Provide`: one item per capability in Interfaces, saying what is needed and why, with no product named
  - `## Bindings`: the pages in this folder (today, one each)
  - Test: both neutral-word commands print nothing for each file.
- [x] 2.3 Group gate: both diagrams render (Assumptions). The link check runs in the joint gate, task 3.3. Result (12/10/2026): both diagrams in `concepts.md` parse and render with Mermaid 11 in the built-in browser.

## 3. Binding Pages (Tier T1; parallel with group 2)

- Link depth from `docs/architecture/bindings/<component>/`: code paths start with `../../../../`, `concepts.md` and the as-built pages with `../../`, the other component folder with `../`. Use inline links, not reference definitions. `check-links.sh` doesn't check anchors, so the group report greps each `#anchor` used against its target heading.

- [x] 3.1 `docs/architecture/bindings/agent-host/claude-code.md`:
  - An opening sentence and a mapping table, Concept to Today's Term.
  - The capability table (Interfaces columns), one row per Agent Host capability, with its Agent Client and Agent Session rows.
  - Session identity: env vars in `crates/agent-office/src/cli/mod.rs` and `crates/agent-office/src/cli/hook.rs`; session id rules in `crates/ao-core/src/model.rs`; `config_dir` required in `crates/ao-core/src/migrations/0001_init.sql` and `crates/agent-office/src/service/agent_api.rs`; the worktree label in `crates/ao-core/src/sessions.rs`.
  - Lifecycle signals: `plugin/hooks/hooks.json`, `crates/agent-office/src/cli/hook.rs`, event names and the `compact` source in `crates/ao-core/src/sessions.rs`, the `/sessions/hook` route in `crates/agent-office/src/service/agent_api.rs`.
  - In-turn delivery: claim, write, ack in `crates/agent-office/src/cli/take.rs`; the injection format and its budget in `crates/agent-office/src/cli/hook.rs`.
  - Wake: background `wait` in `crates/agent-office/src/cli/wait.rs` and `crates/agent-office/src/service/waiters.rs`, decision 0001.
  - Attended signal: `crates/agent-office/src/cli/mod.rs`.
  - Agent instructions: `plugin/skills/agent-office/SKILL.md`.
  - Headless resume: `crates/agent-office/src/service/runner.rs`, including `--permission-mode` and `--allowedTools` scoping and its reuse of the hook's delivery text.
  - Liveness check: `crates/agent-office/src/service/liveness.rs`.
  - Integration installer: `crates/agent-office/src/plugin_install.rs`, the `ClaudeRunner` test seam.
  - Boundary status per D4, and limits.
  - Test: each path exists (check-links for links, `ls` for paths in backticks), and each boundary status matches the code as listed in Review Focus.
- [x] 3.2 `docs/architecture/bindings/platform/macos.md`:
  - The same shape, one row per Platform capability.
  - Supervisor: `crates/agent-office/src/launchd.rs`, the `Launchctl` test seam.
  - Private home: `crates/agent-office/src/paths.rs`, mode and umask.
  - Agent Channel: the Unix socket, the peer check in `crates/agent-office/src/service/auth.rs`, the token file, the socket path length limit in `crates/agent-office/src/paths.rs`.
  - Owner Channel: the loopback port, `crates/agent-office/src/service/browser_auth.rs`, response headers in `crates/agent-office/src/service/shell.rs`. The rule is neutral, so the row links to `security.md`.
  - Single-instance lock: `crates/agent-office/src/service/lock.rs`.
  - Owner notification: `crates/agent-office/src/service/notify.rs` (the `Notifier` trait, `NoNotifier`, the `AGENT_OFFICE_NOTIFIER` override), `macos/notifier/`, `Launchctl::register_app` in `crates/agent-office/src/launchd.rs`.
  - Consent prompt: `crates/agent-office/src/service/dialog.rs`, plus the "Confirm on your Mac" wording in `web/src/views/Settings.vue` and `NotPaired.vue` as a limit.
  - Browser opener: `crates/agent-office/src/cli/open.rs`, which passes the URL on stdin.
  - Process control: process groups and `ps` in `crates/agent-office/src/service/runner.rs` and `crates/agent-office/src/service/liveness.rs`.
  - Release packaging: `.github/workflows/release.yml`, `scripts/release/`, `crates/agent-office/src/signing.rs`, `macos/signing/`, `macos/notifier/build.sh`, `crates/agent-office/build.rs`.
  - Install layout: the binary and the `~/.local/bin` link, and logs under `~/Library/Logs/agent-office/`, all set up in `crates/agent-office/src/launchd.rs`.
  - A short note with two lists. Unix-only modules, using `std::os::unix` or Unix sockets: `paths.rs`, `launchd.rs`, `plugin_install.rs`, `cli/client.rs`, `cli/service.rs`, `service/{mod,notify,runner,liveness,auth,lock}.rs`. macOS-only modules, through `osascript`, `launchctl` or `lsregister`: `cli/open.rs`, `service/dialog.rs`, `launchd.rs`. Implementers re-check both lists against the code. Neither is gated with `cfg`. As built, `service/notify.rs` isn't on the Unix-only list: its only Unix use is in its tests (group 3 finding).
  - Test: the same as 3.1.
- [x] 3.3 Joint gate for groups 2 and 3, run once both are done: `sh scripts/docs/check-links.sh` exits 0. Every Agent Host capability has exactly one row in `bindings/agent-host/claude-code.md`, and every Platform capability exactly one row in `bindings/platform/macos.md`. Each backticked repo path in both pages exists (`ls`). Result (12/10/2026), after merging both groups (`04660d7`): `sh scripts/docs/check-links.sh` exits 0; each capability has exactly one row (group 3 report); every backticked repo path exists.

## 4. Overview and As-Built Pages (Tier T1; after groups 2 and 3)

- [x] 4.1 `docs/architecture/README.md`:
  - The reading order (concepts, then bindings, then as-built), added to `## Pages in This Folder` (task 1.1), which now lists `concepts.md`, the two component contracts and both binding pages, in that reading order.
  - The neutral context diagram (the same as in `concepts.md`) before `## Runtime Topology`, which keeps its heading and gains one sentence calling it the as-built view.
  - `## Domain Model and Glossary` stays as the as-built glossary, with its heading and facts unchanged. It gains one opening sentence pointing to `concepts.md#glossary` for the neutral terms. Where a term's as-built name differs from its role name, the role is named next to it (for example, Session: an Agent Session).
  - The Design Choices item from D4.
  - The bullet about where the page-type list lives is updated if a new place lists page types.
  - Test: the anchor grep in 4.3.
- [x] 4.2 `runtime.md`, `storage.md`, `flows.md`, `security.md`: each opens with a neutral paragraph that names its roles and links to `concepts.md` (D5). Where a section mixes rule and binding, the neutral rule comes first and the binding-only detail moves under a `Today's Binding` subheading. This applies at least to the security sections on the threat model, socket auth and other guards, the runtime sections on processes, the LaunchAgent, files and listeners, and the flows sections on wake, hook delivery and the reopen run. Test: for each of the four pages, the opening-paragraph `awk` from Global Constraints, piped into both neutral-word greps, prints nothing.
  - Result (12/10/2026): for each of the four pages, `awk … | sed -E 's#\]\([^)]*\)#]#g' | grep -niE '<word list>'` and the `\bPATH\b` grep print nothing. The `sed` strip is needed: storage.md's opening links to the agent-host binding page, whose file name would match without it.
- [x] 4.3 Group gate:
  - `sh scripts/docs/check-links.sh` exits 0.
  - Every anchor heading in Global Constraints still exists, checked with `grep -nF` per heading, with the output in the group report.
  - All Mermaid diagrams in `docs/architecture/` render.
  - Result (12/10/2026, at `f06e93e`): link check exits 0; all 17 anchor headings found once (group 4 report); all 8 Mermaid diagrams in `docs/architecture/` parse and render with Mermaid 11 in the built-in browser.

## 5. Pointers and Upkeep (Tier T0)

- [x] 5.1 `AGENTS.md`: the docs map row for `docs/architecture/` names the concepts page and the bindings folder, and Keeping Docs Current gets all three D8 bullets. `openspec/config.yaml` context names `docs/architecture/concepts.md` and the D8 rule in one line. `README.md`'s docs table row for the architecture folder names the concepts page and the bindings. Test: `sh scripts/docs/check-links.sh` exits 0 and `openspec validate add-conceptual-architecture --strict` passes. Result (12/10/2026): link check exits 0; `openspec validate add-conceptual-architecture --strict` passes.

## 6. Archive (on the Branch, After Review)

- [x] 6.1 `openspec archive add-conceptual-architecture --yes --skip-specs`.
  - Then move the roadmap row to Done, linking the archive folder, and update the roadmap summary paragraph.
  - Add D1–D9 to `docs/decisions/README.md`.
  - Test: `openspec validate --all --strict` passes and `sh scripts/docs/check-links.sh` exits 0. Result (12/10/2026): archived as `openspec/changes/archive/2026-12-10-add-conceptual-architecture/`; `openspec validate --all --strict` 18 passed; `sh scripts/docs/check-links.sh` exits 0.

## Acceptance

- `sh scripts/docs/test.sh`: all PASS.
- `sh scripts/docs/check-links.sh`: exit 0.
- `openspec validate --all --strict`: passes.
- The TL;DR heading grep (1.1) prints nothing.
- Both neutral-word commands (Global Constraints) print nothing for `concepts.md`.
- The anchor grep (4.3) finds every heading.
- Every Mermaid diagram in `docs/architecture/` renders.
- A cold-reader review: a reviewer given only `concepts.md` and the two component READMEs names every role, contract and rule, and says what a second host would need.
- Both neutral-word commands print nothing for each of the two component READMEs.
