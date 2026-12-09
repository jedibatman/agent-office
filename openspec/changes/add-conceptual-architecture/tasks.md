# Tasks: Concept-First Architecture Docs

## 1. Remove TL;DR Headings (Tier T0)

- [ ] 1.1 For each of the 17 living docs below, remove the `## TL;DR` heading and its section (D9). The five docs that keep one turn their TL;DR into a short plain summary paragraph with no heading: `docs/roadmap.md`, `docs/architecture/README.md`, `docs/guide.md`, `docs/operations.md`, and `concepts.md` once it exists. The others start straight in, with at most one plain sentence saying what the doc covers. A fact found only in a TL;DR moves into the right section of the body.
  - Files: `README.md`, `AGENTS.md`, `docs/architecture/{README,runtime,storage,flows,security}.md`, `docs/decisions/README.md`, `docs/decisions/0001-wake-idle-session.md`, `docs/development.md`, `docs/guide.md`, `docs/operations.md`, `docs/roadmap.md`, `docs/reference/{it-backend-and-data,it-browser-and-security,it-service-cli-and-agents,it-ux}.md`.
  - In `AGENTS.md`, the archive step says "the roadmap summary".
  - Test: `grep -rniE 'tl;?dr' README.md AGENTS.md CLAUDE.md DESIGN.md docs openspec/specs` prints nothing. The reviewer lists each removed TL;DR fact and where it now lives.
- [ ] 1.2 Group gate: `sh scripts/docs/check-links.sh` exits 0. The `docs/reference/` edits change no description of It beyond the heading removal.

## 2. Concepts Page (Tier T1; parallel with group 3)

- [ ] 2.1 `docs/architecture/concepts.md` has these sections:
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
  - `## Flows`: publish, owner answers, answer reaches the agent (the turn is running, the session is open but idle, the session is closed), unattended reopen, pairing. These are short and link to `flows.md` for the as-built steps.
  - `## What an Agent Host Must Provide`.
  - `## What a Platform Must Provide`.
  - `## Glossary`: neutral terms, "agent provider" listed as another name for agent host, model providers out of scope (D2), and a link to the binding pages.
  - The two diagrams from D6.
  - Test: the neutral-word grep from Global Constraints finds nothing except the allowed glossary line. Each rule names, in the group report, the code file that enforces it today (the report only, not the page).
- [ ] 2.2 Group gate: `sh scripts/docs/check-links.sh` exits 0, and both diagrams render (Assumptions).

## 3. Binding Pages (Tier T1; parallel with group 2)

- [ ] 3.1 `docs/architecture/bindings/claude-code.md`:
  - An opening sentence and a mapping table, Concept to Today's Term.
  - The capability table (Interfaces columns), one row per Agent Host capability, with its Agent Client and Agent Session rows.
  - Session identity: env vars, session id rules, `config_dir`, the worktree label.
  - Lifecycle signals: `plugin/hooks/hooks.json`, `crates/agent-office/src/cli/hook.rs`, event names in `crates/ao-core/src/sessions.rs`.
  - In-turn delivery: the claim, write, ack in `cli/take.rs`; the injection format and budget in `cli/hook.rs`.
  - Wake: background `wait`, decision 0001.
  - Attended signal: `cli/mod.rs`.
  - Agent instructions: `plugin/skills/agent-office/SKILL.md`.
  - Headless resume: `service/runner.rs`, including its reuse of the hook's delivery text.
  - Liveness check: `service/liveness.rs`.
  - Integration installer: `plugin_install.rs`.
  - Boundary status per D4, and limits.
  - Test: each path exists (check-links for links, `ls` for paths in backticks), and each boundary status matches the code as listed in Review Focus.
- [ ] 3.2 `docs/architecture/bindings/macos.md`:
  - The same shape, one row per Platform capability.
  - Supervisor: `launchd.rs`, the `Launchctl` test seam.
  - Private home: `paths.rs`, mode and umask.
  - Agent Channel: Unix socket, `service/auth.rs` peer check, token file, socket path length limit.
  - Owner Channel: loopback port, Host and Origin guard; the rule is neutral, so the row links to `security.md`.
  - Single-instance lock: `lock.rs`.
  - Attention signal: `service/notify.rs`, the `Notifier` trait, `macos/notifier/`.
  - Consent prompt: `service/dialog.rs`.
  - Browser opener: `cli/open.rs`, which passes the URL on stdin.
  - Process control: process groups in `runner.rs`.
  - Release packaging: `.github/workflows/release.yml`, `scripts/release/`.
  - A short note listing the Unix-only modules in the binary.
  - Test: the same as 3.1.
- [ ] 3.3 Group gate: `sh scripts/docs/check-links.sh` exits 0. Every capability in Interfaces appears in exactly one binding page, or is marked "not part of this binding".

## 4. Overview and As-Built Pages (Tier T1; after groups 2 and 3)

- [ ] 4.1 `docs/architecture/README.md`:
  - A reading order near the top: concepts, then bindings, then as-built.
  - The neutral context diagram (the same as in `concepts.md`) before `## Runtime Topology`, which keeps its heading and gains one sentence calling it the as-built view.
  - Glossary entries reworded neutrally, each linking to `concepts.md#glossary` and the binding pages for today's terms, or the glossary replaced by a pointer if `concepts.md` covers every term (the implementer picks one and says which in the group report).
  - The Design Choices item from D4.
  - The bullet about where the page-type list lives is updated if a new place lists page types.
  - Test: the anchor grep in 4.3.
- [ ] 4.2 `runtime.md`, `storage.md`, `flows.md`, `security.md`: each opens with a neutral paragraph that names its roles and links to `concepts.md` (D5). Where a section mixes rule and binding, the neutral rule comes first and the binding-only detail moves under a `Today's Binding` subheading. This applies at least to the security sections on the threat model, socket auth and other guards, the runtime sections on processes, the LaunchAgent, files and listeners, and the flows sections on wake, hook delivery and the reopen run. Test: the neutral-word grep over each opening paragraph finds nothing.
- [ ] 4.3 Group gate:
  - `sh scripts/docs/check-links.sh` exits 0.
  - Every anchor heading in Global Constraints still exists, checked with `grep -nF` per heading, with the output in the group report.
  - All Mermaid diagrams in `docs/architecture/` render.

## 5. Pointers and Upkeep (Tier T0)

- [ ] 5.1 `AGENTS.md`: the docs map row for `docs/architecture/` names the concepts page and the bindings folder, and Keeping Docs Current gets the D8 rule. `openspec/config.yaml` context names `docs/architecture/concepts.md` and the D8 rule in one line. `README.md`'s docs table row is updated if it describes the architecture folder. Test: `sh scripts/docs/check-links.sh` exits 0 and `openspec validate add-conceptual-architecture --strict` passes.

## 6. Archive (on the Branch, After Review)

- [ ] 6.1 `openspec archive add-conceptual-architecture --yes --skip-specs`.
  - Then move the roadmap row to Done, linking the archive folder, and update the roadmap summary paragraph.
  - Add D1–D9 to `docs/decisions/README.md`.
  - Test: `openspec validate --all --strict` passes and `sh scripts/docs/check-links.sh` exits 0.

## Acceptance

- `sh scripts/docs/test.sh`: all PASS.
- `sh scripts/docs/check-links.sh`: exit 0.
- `openspec validate --all --strict`: passes.
- The TL;DR grep (1.1) prints nothing.
- The neutral-word grep over `concepts.md` finds only the allowed glossary line.
- The anchor grep (4.3) finds every heading.
- Every Mermaid diagram in `docs/architecture/` renders.
- A cold-reader review: a reviewer given only `concepts.md` names every role, contract and rule, and says what a second host would need.
