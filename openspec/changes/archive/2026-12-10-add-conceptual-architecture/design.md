# Design: Concept-First Architecture Docs

## Context

See `proposal.md` for why. On 12/9/2026 two read-only discovery passes at `aa3d82e` looked at the docs, without seeing each other's work: a system-architect pass (concepts, seams, risks of overclaiming) and a planning pass (gap analysis, structure, spec impact). They reached the same shape. Both say what's already true:

- The browser app (`web/`) and the core library (`crates/ao-core`) are mostly neutral about host and OS. The exceptions are "Confirm on your Mac" in `web/src/views/Settings.vue` and "on this Mac" in `NotPaired.vue`, and the host terms in `crates/ao-core/src/model.rs` (`SessionId`, sized for `claude --resume`) and in `crates/ao-core/src/sessions.rs`.
- The answer machinery (versions, claim, lease, ack) is neutral too.
- The agent-host binding is tangled into core session code and the wire format.
- Only notifications have a real swap point in code.

Implementers take their facts from the code, not from those reports.

## Goals / Non-Goals

**Goals:**
- A reader who knows nothing about Claude Code or macOS can name every role, the contracts between them, and the rules that hold everywhere, from `docs/architecture/concepts.md` and the two component contracts (`bindings/agent-host/README.md`, `bindings/platform/README.md`) alone.
- For each role, a reader can see how today's binding meets it and whether the code has a real boundary there.
- Someone weighing a second agent host or OS can read off what it must provide.
- No living doc has a `## TL;DR` heading.

**Non-Goals:**
- Changing code, schema, API, plugin, skill or specs.
- Naming or sketching other agent hosts or operating systems.
- Describing interfaces the code doesn't have. The docs describe roles; boundary status is reported as found.
- Editing archived changes or the active `add-self-update` and `switch-over-trial` changes.

## Decisions

The owner decided all of these on 12/9/2026 on the decisions page (two rounds).

### D1. Concepts Page and a Bindings Folder

The bindings folder has one subfolder per neutral component that a binding fills: `bindings/agent-host/` holds `claude-code.md`, and `bindings/platform/` holds `macos.md`. A second host or OS is a new file in the matching folder. The owner asked for this on 12/10/2026 when reviewing the plan (round 1 of the plan page): "folders that map to the generic or canonical component with which it is binding to". It replaces the earlier flat `bindings/` folder. On 12/10/2026, plan page version 3, the owner also chose that each component folder opens with a neutral `README.md` holding that component's contract, the must-provide checklist (D3). Opening the folder shows the contract, then every binding that meets it. Rejected alternatives: component folders with the checklists kept in `concepts.md`, and a folder per platform capability, which would spread one OS over 11 short files.

Add `docs/architecture/concepts.md` and `docs/architecture/bindings/agent-host/claude-code.md` and `docs/architecture/bindings/platform/macos.md`. The overview gives the reading order: concepts, then bindings, then the as-built pages (`runtime`, `storage`, `flows`, `security`). Binding rows link into the as-built pages instead of repeating them. Rejected alternatives:
- Two flat pages (`concepts.md`, `bindings.md`). `bindings.md` would grow with every binding.
- Every page split into concept and as-built halves. That scatters the story.
- Ports and adapters (`core`, `ports`, `adapters/`). It describes interfaces the code doesn't have.

### D2. "Agent Host" Is the Term

"Agent host" names the program that runs agent sessions and offers lifecycle signals, context delivery and resume. Today that is Claude Code. The glossary lists "agent provider" as another name. It also says that model providers (who serves the model the host runs) are out of scope: Agent Office never talks to a model. The owner asked whether agent provider and model provider differ inside this app. They don't: the app's only seam is with the agent tool. The owner picked "agent host" so readers from the wider ecosystem, where "provider" means the model backend, don't misread it. Rejected alternatives: "agent provider", "agent app".

### D3. A Neutral "Must Provide" Checklist, No Other Products Named

`bindings/agent-host/README.md` and `bindings/platform/README.md` list what any agent host and any platform must provide (the checklists live only there, per D1), and `concepts.md` links to both. None of these pages, nor the binding pages, names or sketches another host or OS. Rejected alternatives:
- Map only today's binding.
- Sketch Codex, Linux and Windows. That guesses at other tools and reads as a commitment.

### D4. Boundary Status per Capability, Plus One Design Choice

Each binding row gives the code's boundary status:
- **Explicit:** a trait or module that a second binding could swap in.
- **Test seam:** a trait that exists for tests and uses the binding's own verbs.
- **Tangled:** binding terms or assumptions in core code or the wire format.
- **None:** fixed in one module, with no seam at all.

Each row cites repo-relative files with no line numbers. The overview's Design Choices section gains one item: the code isn't split along these roles, on purpose (narrow use, one host, one OS). Concrete binding leaks are listed in the binding pages, not under Known Gaps. Making the agent-host seam explicit in code is a separate follow-up change. Rejected alternatives: a Known Gap for each tangled seam, or not mentioning it.

### D5. As-Built Pages Keep Their Detail

Each of `runtime.md`, `storage.md`, `flows.md` and `security.md` opens with a neutral paragraph naming the roles it covers, linking to `concepts.md`. Where a section mixes rule and binding, the neutral rule comes first and the binding-only detail moves under a `Today's Binding` subheading inside that section. Every heading listed under Global Constraints (anchors) stays word for word. Rejected alternatives: only a header line; moving all binding detail into the binding pages, which would break anchors.

### D6. Neutral Diagram First

`concepts.md` has two diagrams:
- a context diagram with neutral labels only (Owner, Owner UI, Office Service and its parts, Agent Host with Agent and host integration, Platform)
- a neutral delivery sequence (publish, held, in-turn delivery or wake, claim, write, ack)

The overview shows the same context diagram near its top, straight after `## Pages in This Folder` and before its Component Map and Runtime Topology, so a reader meets roles before modules (branch review, 12/10/2026). Runtime Topology keeps its heading and gets a sentence calling it the as-built view. The two copies of the context diagram are kept identical: a change to one updates both. The answer-lifecycle state diagram in `flows.md` is already neutral: `concepts.md` links to it rather than copying it. Rejected alternative: moving the as-built topology to `bindings/platform/macos.md`.

### D7. Specs Unchanged; Docs Only

No deltas (`skip_specs: true`), so the archive runs with `--skip-specs`. The specs that are specific to a platform or host correctly describe today's binding, and no requirement links into `docs/architecture/`. Rejected alternatives:
- Neutral wording for five spec Purpose lines.
- Renaming capabilities.

### D8. Upkeep Rule

`AGENTS.md` (Keeping Docs Current) and the context in `openspec/config.yaml` both say:
- A change to a role, a contract between roles, or a rule that holds everywhere updates `concepts.md`.
- A change to what an agent host or a platform must provide updates that folder's component contract (`bindings/<component>/README.md`). A new binding is added to that README's `## Bindings` list.
- A change to how a binding meets a capability updates that binding page.

The two `README.md` files are called *component contracts* everywhere, so they aren't confused with the `## Contracts` section of `concepts.md`.

The `AGENTS.md` docs map lists the new pages. Rejected alternative: relying on the existing general rule.

### D9. No TL;DR Headings; Summary Paragraphs Where Chosen

Remove the `## TL;DR` heading and its section from the 17 living docs. A short plain summary paragraph, with no heading, opens these five:
- `docs/roadmap.md`
- `docs/architecture/README.md`
- `docs/architecture/concepts.md`
- `docs/guide.md`
- `docs/operations.md`

Every other doc starts straight in after its title, with at most one plain sentence saying what it covers where the doc has none.

A fact that appears only in a TL;DR moves into the right section of the body; nothing true is lost. `AGENTS.md`'s archive step says "the roadmap summary" instead of "the roadmap TL;DR". Archived changes are left as they are. The check looks for TL;DR *headings*, so prose that mentions the word (such as this decision's title in the decisions index) is fine.

The owner asked for this on 12/9/2026 ("cut this TL;DR … out on every single markdown file") and chose the five docs on the decisions page. The owner's global writing rule was updated to match: no TL;DR heading, and a summary paragraph only where a doc needs one.

## Global Constraints

- **Clean room (hard):** never open, search or quote It's source, binary or repository. Facts come from this repo's code at the branch base (`aa3d82e`). `docs/reference/` stays the only place It is described. Editing those files here is limited to removing the TL;DR heading and keeping its facts.
- **Accuracy:** every claim about the binding or a boundary names its repo-relative source file, plus a function or type where useful. No line numbers.
- **Neutral pages:** `concepts.md`, `bindings/agent-host/README.md` and `bindings/platform/README.md` each pass the neutral-word check: for each file `F`, both commands below print nothing. The `sed` removes link targets (such as `claude-code.md`) before the check, so only link text is checked.

  ```sh
  sed -E 's#\]\([^)]*\)#]#g' "$F" | grep -niE 'claude|macos|\bmac\b|launchd|launchagent|launchctl|lsregister|launchservices|applescript|osascript|sqlite|\brust\b|swift|typescript|\bunix\b|\bbash\b|\bhooks?\b|plist|library|4790|127\.0\.0\.1|\bvue\b|\bsse\b|server-sent|\bwal\b|codesign|plugin|\bskills?\b|socket|getpeereid|umask|github|notification center|system settings|~/|sessionstart|userpromptsubmit|posttooluse'
  sed -E 's#\]\([^)]*\)#]#g' "$F" | grep -nE '\bPATH\b'
  ```

  - Links to binding pages use neutral link text, such as `[the binding pages](bindings/)` or `[today's agent host](claude-code.md)`.
  - The neutral opening paragraph of each of the four as-built pages passes the same check, applied to that paragraph only. This prints the paragraph: `awk '/^#/ && !p {next} NF {p=1; print; next} p {exit}' <page>`. Pipe it into the same `sed` step, then into the two greps (`awk … <page> | sed -E 's#\]\([^)]*\)#]#g' | grep …`), so link targets are stripped after the paragraph is pulled out.
  - `CSP`, `cookie`, `HTTP` and `browser` are allowed: they belong to the portable web app, not to a binding.
- **Role vocabulary:** use exactly the names under Interfaces, the same on every page.
- **Anchors to keep word for word:**
  - `README.md`: `## Purpose and Scope`, `### Non-Goals and Anti-Goals`, `## Design Choices as Built`, `## Known Gaps`, `## Runtime Topology`
  - `storage.md`: `## Schema Version and the Concurrent-Branch Hazard`
  - `flows.md`: `## Release Pipeline`, `## Unattended Reopen`
  - `security.md`: `## Pairing and the Session Cookie`
  - Also linked from the new pages (groups 2 and 3), so keep them too: `flows.md`: `## Publish, Answer, Delivery`, `## Answer Lifecycle`, `## Install and Upgrade`; `security.md`: `## Threat Model`, `## Socket Auth`, `## TCP Host, Origin and Header Guard`, `## CSP and Headers`, `## Other Guards`.
  - Implementers check each heading's exact current text and level, and keep it.
  - Repeated `### Today's Binding` subheadings on one page get numbered anchors (`#todays-binding-1`). That is acceptable; nothing links to them.
- **Style:**
  - Title Case headings, and no `TL;DR` heading anywhere.
  - Plain, short sentences.
  - Tables only for real structure.
  - Each Mermaid diagram has one sentence before it saying what it shows.
  - No absolute local paths. Home-relative `~/` paths in binding pages are fine.
- **Link check:** `sh scripts/docs/check-links.sh` stays clean. It doesn't check anchors, so the anchor list is checked with grep.

## Interfaces

The role and capability names below are the shared vocabulary. Group 2 defines them in `concepts.md`; groups 3 and 4 use them as written.

- **Roles:**
  - Owner
  - Owner UI
  - Office Service, whose parts are Page Store, Answer Ledger, Session Registry, Change Feed, Attention Policy, Reopen Policy and Owner Access (pairing codes, browser sessions and the Agent Channel secret)
  - Agent
  - Agent Session
  - Agent Client
  - Agent Host, with its Host Integration: what the Integration Installer puts into the Agent Host to send Lifecycle Signals, do In-Turn Delivery and give the Agent Instructions (a part of the Agent Host, named in the D6 diagram; added by group 2)
  - Platform
- **Agent Host capabilities:**
  - Session Identity
  - Command Access (the Agent can run the Agent Client as a command from inside its session; added by the group 2 and 3 review fixes)
  - Lifecycle Signals
  - In-Turn Delivery
  - Wake
  - Attended Signal
  - Agent Instructions
  - Headless Resume
  - Liveness Check
  - Integration Installer
- **Platform capabilities:**
  - Supervisor
  - Private Home
  - Agent Channel
  - Owner Channel
  - Single-Instance Lock
  - Owner Notification
  - Consent Prompt
  - Browser Opener
  - Process Control
  - Release Packaging
  - Install Layout (where the binary lives, the Agent Client on the search path, where logs go)
- **A needed role or capability not listed here** is raised in the group report and added to this list in the same commit. It is never invented on one page only.
- **Portable choices, not bindings:** the store engine and the web app with its live-update stream. They are named in the overview's component map and in the as-built pages, not in the binding pages.
- **Group 1 produces** the 17 docs without TL;DR headings. Groups 2–4 edit some of the same files afterwards, so group 1 runs first.
- **Group 2 produces** `docs/architecture/concepts.md`. Its heading anchors are used by the binding pages: `## Roles`, `## Contracts`, `## Rules That Hold Everywhere`, `## Flows`, `## Glossary`. Group 2 also produces `docs/architecture/bindings/agent-host/README.md` and `docs/architecture/bindings/platform/README.md`. Each has a `## What It Must Provide` checklist, one item per capability in Interfaces, and a `## Bindings` list of the pages in its folder.
- **Group 3 produces** `docs/architecture/bindings/agent-host/claude-code.md` and `docs/architecture/bindings/platform/macos.md`. Each links to its folder's `README.md` for the contract, and has a capability table whose columns are `Capability`, `How It Is Met`, `Where in Code`, `Boundary in Code`, `Limits`. Groups 2 and 3 can run in parallel, because their write sets are disjoint. They link into each other's files, so they share one link gate (task 3.3), which runs after both are done.
- **Group 4** edits the overview and the four as-built pages, after groups 2 and 3.
- **Group 5** edits `AGENTS.md`, `README.md`'s docs table and `openspec/config.yaml`, after group 4.

## Review Focus

- The neutral pages are really neutral (the word list), and they still say something concrete. Contracts and rules should be specific enough to test a second binding against.
- No overclaiming. Each boundary status matches the code. In particular:
  - Lifecycle event names and the `compact` source in `crates/ao-core/src/sessions.rs`.
  - `config_dir` required in `crates/ao-core/src/migrations/0001_init.sql` and the agent API.
  - Reopen fixed in `crates/agent-office/src/service/runner.rs` and liveness in `liveness.rs`.
  - `Launchctl` and `ClaudeRunner` as test seams.
  - `Notifier` as the one explicit seam.
  - Unix-only code in the binary, kept apart from macOS-only code.
  - Host terms in `crates/ao-core/src/model.rs`, the `/sessions/hook` route in `crates/agent-office/src/service/agent_api.rs`, and the macOS wording in `web/src/views/Settings.vue` and `NotPaired.vue`.
- Every Agent Host capability has exactly one row in `bindings/agent-host/claude-code.md`, and every Platform capability exactly one row in `bindings/platform/macos.md`. A capability that the binding doesn't meet is still listed, marked "not part of this binding".
- No fact is lost when a TL;DR is removed.
- The listed anchors still exist, and the diagrams render.

## Assumptions

- The Mermaid diagrams are checked the same way as in `restructure-docs`: each is rendered in a scratch page in the app's built-in browser, using Mermaid from the jsDelivr CDN.
- A follow-up change to make the agent-host seam explicit in code is proposed as a separate session card when this change closes. It isn't planned here.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 | Fresh plan reviewer (general-purpose) | 5: the TL;DR gate would match the D9 title in the decisions index; the release-build claim was wrong (`**/*.md` is ignored); the glossary choice in 4.1 was left open and either option lost facts; the parallel groups 2 and 3 failed each other's link gates; the vocabulary missed owner access and the install layout, and had two near-duplicate names | Gate now matches headings only; proposal Impact corrected; 4.1 decided (as-built glossary kept, pointer added); joint gate 3.3; Owner Access, Install Layout and Owner Notification added, plus a rule for adding missing names. Minors folded in: exact neutral-word commands, full paths and named evidence for each binding row, Unix-only and macOS-only lists kept apart, the anchor level fixed, the overview's page map given a home, two more rules, and context no longer overclaims neutrality |
| 2 | The same reviewer, confirmation pass over `ba27da9` | 0. All round-1 findings were resolved, and the grep commands were checked under macOS grep. Three minors: neutral link text, the wake row paths, a command to pull out the opening paragraph | All three folded in. No further material findings |
| 3 | Owner, plan page versions 2 and 3 | Requested changes: bindings in folders per neutral component. Then picked layout B: each component folder has a contract README | D1 and D3 revised. Binding pages moved to `bindings/agent-host/` and `bindings/platform/`. The must-provide checklists moved from `concepts.md` into the two READMEs (task 2.2, group 2). The neutral-word check now strips link targets and covers the READMEs |
| 4 | Fresh plan reviewer, confirmation pass over the owner's layout revision | 1: the upkeep rule (D8) still routed must-provide changes to `concepts.md` | D8 gets a third bullet for the component contracts, and task 5.1 carries all three. The READMEs are named "component contracts". Minors folded in: the page list includes the READMEs, and there's a link-depth note for group 3. Closed with this fix; the remaining items were minor |
| 5 | Implementation reviews, 12/10/2026 | Group 1 (docs auditor): 0 material, 4 minor. Groups 2 and 3, reviewed in parallel. The rules-against-code reviewer found 4 material: headless resume overclaimed, no trust boundary, Stop described wrongly, main-versus-helper missing from the host contract. The cold reader, given only `concepts.md` and the two component contracts, found 1 material: no Required or Optional marking on the must-provide items. The cold reader also answered every question (roles, contracts, rules, flows, what a second host or OS needs) from those pages alone. The bindings-against-code reviewer found 0 material. A confirmation pass then found 1 material: the fail-open disclosure had been dropped from rule 11. Group 4 (docs auditor): 1 material, "The run." out of order in `flows.md` | All fixed in `f3d9e5b`, `f74f818`, `ee2eb39` and `d2acf0b`. Command Access and Host Integration were added to Interfaces |
| 6 | Branch review, tier T1, two lanes, 12/10/2026 | Docs against code: 1 material, the PR draft would be wrong before or after the archive. Plan and reader fidelity: 2 material, the macOS page named another OS (against D3), and the overview showed modules before roles. Plus minors | Fixed in the commit after `d2acf0b`. The PR text is finalised after the archive |
| 7 | Confirmation passes over the branch-review fixes and the archive commit, 12/10/2026 | 0 material from both lanes. The PR text was checked true against the archive commit | Two minors folded in: this row, and D4's title aligned with the decisions index. No further material findings |
