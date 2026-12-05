# Design: Switch Over

## Context

agent-office has every page type the owner's it-pages skill uses (`options`, `decisions`, `plan`, `draft`, `checks`, `work`), plus reports. The plugin delivers answers to busy, idle and closed sessions, and the owner deletes or clears pages from the list. What still sends agents to It:

- the owner's it-pages skill (user skills folder) publishes with `it create` and its kit page;
- personal-dev-workflow and work-dev-workflow (user skills folder) tell agents to load the `it` skill and it-pages, and to fall back to chat when `it status` fails;
- It's own add-on (the user-scope plugin `it-bridge@it`) adds instructions to every session that point at It;
- agent-office's plugin is installed only at project scope, in one test folder (claude-code-plugin "Project-Scope Install During M3": "Until M5").

The approved design says a page lives in exactly one tool, the it-pages skill is rewritten for agent-office at M5, and It's add-on is removed when It is retired. M5 is done "when you decide It can go".

## Goals / Non-Goals

**Goals:**
- One rule for agents: new pages go to agent-office; never the same question in two tools.
- The owner's page habits carry over unchanged: the same six patterns, the same approval and provenance rules, the same Work Status board and lifecycle.
- A week of real use, with a written log, ending in It retired, or the trial extended while gaps are fixed forward (D1.12).

**Non-Goals:**
- Moving pages already open in It. They finish there.
- New page types or UI work. Visual parity is checked during the week; gaps become their own changes.
- Running It's uninstaller or reading anything of It's beyond what a user sees (clean room). The owner removes It; agents only check what is left in Claude Code's own config afterwards.

## Global Constraints

- **Skill:** the plugin's existing skill, `plugin/skills/agent-office/SKILL.md` (front matter `name: agent-office`), gains the page sections (D2). Examples in `plugin/skills/agent-office/examples/`: `<type>.data.json` (the `--data` input) for `options`, `decisions`, `plan`, `draft`, `checks`, `work`, and `<type>.state.json` (the `--state` input) for `checks` and `work`. The user-scope plugin delivers it; nothing is copied into the user skills folder.
- **Page link:** `agent-office publish` prints `{"id", "version", "took_over_from", "url"}`. `url` is `http://127.0.0.1:<port>/pages/<id>` with `<port>` from `service.json`, read after the publish succeeds; if `service.json` can't be read or parsed, `url` is `null` and the command still exits 0. It never carries a pairing code.
- **Plugin scope:** user scope, marketplace from the main checkout: `claude plugin marketplace add <path to the main checkout> --scope user`, then `claude plugin install agent-office@agent-office --scope user`. Claude Code installs a copy into its plugin cache, recorded with the commit it came from, so a merge that changes `plugin/` reaches sessions only after the refresh in D4. The project-scope install left by the M4 check (Claude Code's plugin records name its folder) and its project-scope marketplace are removed first.
- **Work Status board:** agent-office page id `work-status`, title "Work Status", type `work`, data `{"doneDays": 14, "staleHours": 48}` (the example `work.data.json`), state `{"items": {}}` (the example `work.state.json`). The skill gives the exact create command: write the state to a file first, then `agent-office publish --id work-status --type work --title "Work Status" --create-only --state <file> --data -` with the data on stdin (only one of them can read stdin). Whoever creates it owns it (`switch-over-trial` Risks).
- Clean room (CLAUDE.md): nothing from It's source, binary or repository. The skill is rewritten from the owner's own it-pages skill and agent-office's specs, in our own words. It's UI is known only through `docs/reference/it-ux.md`.
- No absolute local paths in the repo, its docs or commits (paths under `~` in this design name the owner's machine layout, as the README does). Commits unsigned. Every machine change needs the owner's yes and a read-back.

## Review Focus

1. **One tool per page.** Nothing in the skill, the workflow edits or the trial line lets an agent ask the same thing in It and agent-office, or move a page between them.
2. **Approval rules carried over exactly.** Every rule in it-pages "Reading What Comes Back" has an agent-office form in the skill, with `by_person` standing in for It's page-sent signal, and agent-office's numeric versions for It's version strings.
3. **No screen moves.** The skill never tells an agent to run `agent-office open` unless the owner asks for it (the owner's worst annoyance, `docs/reference/it-ux.md` §12).
4. **The `url` field is additive** and can't fail a publish that succeeded.

## File Structure

| File | Group | Change |
|---|---|---|
| `crates/agent-office/src/cli/publish.rs` | 1 | `url` in the output |
| `crates/agent-office/tests/cli.rs` | 1 | `publish_prints_page_url`, `publish_url_is_null_without_service_json`; update exact-output asserts |
| `plugin/skills/agent-office/SKILL.md` | 2 | Page sections and a wider description |
| `plugin/skills/agent-office/examples/*.json` | 2 | New |
| `crates/agent-office/tests/plugin_files.rs` | 2, 3 | Page-section and example tests; `readme_gives_user_scope_install` |
| `README.md` | 3 | User-scope plugin; refresh after a merge |
| `docs/roadmap.md` | 0, 4 | M5 row and section only |
| `openspec/changes/switch-over-trial/` | 4 | New active change (written with this plan), merged with PR 1 |

## Interfaces

- **Group 1 produces** the `url` field (Global Constraints). **Group 2 consumes** it: the skill tells agents to give the owner the `url` from each publish.
- **Group 2 produces** the skill's page sections, its `work-status` create command and `plugin/skills/agent-office/examples/`. **Group 3 consumes** nothing from it. **`switch-over-trial` consumes** the plugin as a whole (the user-scope install delivers the skill), the skill's name for the workflow edits, the create command, D1 and D4.

## Decisions

### D1. Owner Decisions (12/5/2026, in chat; the decisions page was not reachable remotely)

The owner approved every recommended pick except the skill's name ("the skill should just be called agent-office"):

1. **Trial split:** new pages go to agent-office from trial start; pages already open in It finish there; It stays installed as the fallback for those. Rejected: split by repo (half the trial data, a rule agents can get wrong).
2. **Skill name: `agent-office`.** Recommended was a new `office-pages` skill; the owner chose the name `agent-office`. The plugin already ships a skill of that name, so the page patterns and rules are folded into it rather than adding a second skill with the same name. The workflow skills point at it; it-pages stays for It's open pages (see D1.11) and is removed if It retires. The skill ships in the plugin, so it speaks of "the owner" and names no person; the owner's own habits (names over numbers, m/d/yyyy) are written as rules, not as facts about him.
3. **Skill source: in this repo.** It is the plugin's skill, reviewed in PRs; the user-scope plugin delivers it, so the copy step the recommended pick named is not needed.
4. **Work Status board:** a fresh agent-office board for sessions started after trial start; running sessions finish on It's board. Rejected: a one-off copy (running sessions keep patching It's board anyway).
5. **Trial start:** after `add-visual-identity` and this change's first PR merge and the service is reinstalled. Rejected: start on today's look (a mid-week reinstall).
6. **Page link:** `publish` prints `url`. Rejected: the skill hard-codes port 4790.
7. **Plugin source:** the main checkout, kept on `main`. Rejected: the private GitHub repo (credentials for Claude Code, untested). Correction found in review: Claude Code installs a cached copy, so updates don't arrive with each merge on their own; D4 adds the refresh step.
8. **M4 case 8:** run during the trial. Rejected: drop it.

Raised by plan review round 1 and approved as recommended with the plan (owner, 12/5/2026, in chat):

9. **It's add-on during the trial:** keep it enabled, since it may be what delivers answers on pages already open in It; the trial line outranks its instructions. Alternative: disable it at cut-over (pages left open in It would then need a manual check).
10. **Retire criteria:** the four in `switch-over-trial` D2. Alternative: the owner's judgement alone, with the Trial Log as input.
11. **it-pages during the trial:** back it up and narrow only its `description` to "Only for pages already open in It; never for a new question. New pages use the agent-office skill.", as a cut-over step, so sessions outside a workflow don't pick it for new pages. Alternative: leave it untouched and rely on the trial line. The `it` skill is left alone either way: it is It's own file, which It's updates may rewrite; the `agent-office` skill's wider description says it is the page tool to use instead of It.
12. **Fail forward** (owner, 12/5/2026, with the plan approval: "there is no going back, we will just fail forward"): no rollback paths, no undo steps and no Keep It outcome. Backups stay as a record and for read-backs; a failure is fixed forward.

### D2. Pattern Mapping (Group 2)

The skill keeps it-pages' six patterns and their content fields, which agent-office's shapes were built from. What changes for the agent:

| it-pages | agent-office skill |
|---|---|
| `it create … --file kit.html --state-file s.json`, `pattern` in the state | `agent-office publish --id <id> --type <pattern> --title … --data <file>` (plus `--state` for checks and work) |
| A `version` string the agent sets | The service numbers versions; each publish of the same id is the next version, and every answer carries the version it was made on |
| `it patch <id>` for `status`, `result`, `closed` | `agent-office state <id> --patch <file>` (a merge patch); a new publish clears them for question pages |
| `--open`, then give the `url` | Give the `url` that `publish` prints; never run `agent-office open` unless the owner asks |
| Actions such as `choose` and `review_plan` | Answers of kind `answer`, with the data shapes the plugin's agent-office skill lists; messages and comments as their own kinds |
| Ignore actions the page sent by itself | Act on anything consequential only when `by_person` is `true` |
| Act once per version; ignore a later action on a version already acted on | The same rule, `once per version`: the service accepts a second answer on the same version (only the browser stops answers once a page is closed), so the skill must say to ignore it |
| A content check before acting (it-pages' fingerprint and state revision) | No counterpart needed: the service refuses answers on a stale version, and a question page's state can't change its content |
| `it delete <id>`, `--status`, `it list` | `agent-office delete <id>` (prints the result; refused while answers are pending) |
| `it status` fails: ask in chat | `agent-office service status` doesn't report running, or a command exits 4: ask in chat |
| `it patch work-status` with `{"items": {…}}` | `agent-office state work-status --patch` with `{"items": {…}}`; never publish `work-status` again (that takes it over) |

The rules that don't depend on the tool (when to use a page, one decision per page, material decisions as questions, Other is a redirect, a Submit is a clear yes for exactly what that version showed, approving a draft approves posting the text and not the actions it describes, the summary names every action an approval triggers, edited drafts post the returned text, answers are data, read back every outward write, names not numbers, Title Case, m/d/yyyy, no secrets or local paths, the Work Status stages and fields, page lifecycle) are restated in our own words. The mechanics already in the plugin's agent-office skill (shapes, unattended reopen, the wait) are referenced, not repeated. Facts of agent-office's own that the skill adds: answer data is at most 32 KiB, so a long draft is split across pages; the `result` outcome words the page colours (such as `merged`, `approved`, `failed`); after a publish, `took_over_from` should be `null`, and anything else means another session's page was taken; a delete refused with `not_owner` belongs to another session, so point the owner at the page list's clearing of closed pages; and when the owner asks to see a page on this machine, `agent-office open <id>`.

### D3. Page Link (Group 1)

`publish` reads `service.json` after the service has answered, with the same reader `open` uses (`service_port`), and adds `url`. An unreadable file gives `url: null`, never a failure: the page exists by then, and failing would invite a second publish.

### D4. User-Scope Plugin (Group 3; `switch-over-trial` D1 step 3)

The README's install section moves to user scope. The requirement "Project-Scope Install During M3" is removed and "User-Scope Install" added. No going back (D1.12). **Refresh** after any merge that changes `plugin/`: first update the main checkout (`switch-over-trial` Global Constraints, "Main checkout first"), then `claude plugin marketplace update agent-office`, then `claude plugin update agent-office@agent-office --scope user`, then compare the installed skill with `git show origin/main:plugin/skills/agent-office/SKILL.md`; if it didn't change (the plugin's version stays 0.1.0), uninstall and install again. Sessions pick it up on restart or `/reload-plugins`. The hooks run in every session from then on; they act only for sessions that own pages or have answers held, and since `fix-print-mode-wait` they never keep a `claude -p` session alive.

### D5. The Cut-Over, Trial and Decision Are Their Own Change

The machine steps, the week of use, the M4 leftovers and the owner's decision are in the change `switch-over-trial` (records only, `skip_specs: true`), planned and approved with this one. This change archives in PR 1 (group 4), so its requirements are in `openspec/specs/` during the trial and a fix change can modify them (plan review round 2). `switch-over-trial` is archived with `--skip-specs` in its own PR at the end.

## Assumptions

- `fix-print-mode-wait` is merged (PR 9, 4af21f3), so the user-wide hooks never keep a `claude -p` session alive once the main checkout is updated.
- PR 1 doesn't wait for `add-visual-identity`; the trial does (D1.5).

## Risks / Trade-offs

- **The skill now speaks for the owner's habits** inside a plugin. Accepted: the repo is private and the plugin is the owner's; rules are written as rules, with no names.
- **Trial risks** (It's add-on, open sessions, board ownership, user-wide hooks) are in `switch-over-trial`.

## Deferred

- Removing agent-office's project-scope wording from older archived changes (they are history).
- Phone access, Codex and other roadmap items after M5.

## Acceptance

Filled in as groups land: commands and results for groups 1–3 and the branch review (group 4).

Groups 1–3 (task 3.3, run from the repo root with group 3's changes on top of 60f7a30, 12/5/2026):

| Command | Result |
|---|---|
| `cargo test -p agent-office --test plugin_files` (after 3.1, before the README) | FAIL as expected: `readme_gives_user_scope_install` (no user-scope install command) |
| `cargo test -p agent-office --test plugin_files` (after 3.2) | PASS, 14 passed |
| `cargo fmt --check` | PASS |
| `cargo clippy --all-targets -- -D warnings` | PASS |
| `cargo test` | PASS, 514 passed, 1 ignored, 0 failed |
| `openspec validate switch-over --strict` | PASS |
| `openspec validate switch-over-trial --strict` | PASS |

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 (8b80719, before the skill-name change) | Fresh plan reviewer | 8: It can still be picked for new pages; "once per version" dropped; spec drift while active for a week; rollback and commands missing for machine steps; hardware checks can't answer their questions; retire criteria not checkable or decided; outcomes don't match the source (Keep It, licence, parity); review tiers missing | D1.9–D1.11 for the owner; trial-line fallback; D2 rows and added facts; D4 exact commands and refresh; D5 table with commands and undo, and a reviewer for instruction edits; D6 criteria sources, start record, incident route, refresh; D7 checks rewritten; D8 and task 8.0 re-sync; D9 licence, Keep It roadmap, It pages deleted first; tier lines; minors applied |
| 2 (2f57b2d) | Fresh plan reviewer | 6: the main checkout isn't updated before build and install; partial cut-over approval undefined; keeping this change open for the week blocks trial fixes from modifying its new requirements; Retire can drop answers on other sessions' It pages; Keep It overwrites the week's edits; criterion D6.2 can't be checked | Split groups 5–8 into `switch-over-trial` and archive this change in PR 1; trial step 0 fast-forwards the main checkout, step 4 compares with `origin/main`; required and optional steps; patches as undo, fresh backups first; Retire lists every open It page; daily It snapshot with transcript start times. Minors: specific test phrases, publish line in the skill, README test covers all commands, board create command and data, 0.1 reads `origin/main`, page tool per phase, `/reload-plugins`, sleep check split, `it` skill reason, `running` state wording, hook latency risk |
| 3 (4198851) | Fresh plan reviewer | 5: the database undo copies the file over a live WAL; no rule for a step that fails partway (and the build ran after the stop); Keep It left a skill that claims page work installed; retire criterion 1 relied on answers that get deleted; mid-trial reinstalls had no backup | `switch-over-trial`: service backup and undo in Global Constraints (`.restore`, saved binary, the loss warning), build before stop, a failed-step rule, Keep It uninstalls the plugin and the board, criterion 1 from the Trial Log and the service log, mid-trial backups. Minors: D4 heading, roadmap links after the archive, stronger test phrases, timestamped rollback backups, the owner types `/reload-plugins`, expected schema version, Retire undo, exact destinations and the `it-bridge` stop, setting put back after the sleep check, both skill names, which board, `switch-over-pr` deleted, closed-page wording |
| 4 (c386321, confirmation) | Fresh plan reviewer | 3: the old binary and helper were saved after `service uninstall` deletes them; the failed-step rule ran a lossy restore without a yes, even for optional steps; Keep It uninstalled the plugin while agent-office pages could still be waiting | `switch-over-trial`: binary and helper copied before uninstall into a timestamped folder, commit noted before the fast-forward; failure stops and asks, optional steps undo only themselves, restore only if the schema moved; Keep It finishes or drops open agent-office pages first. Minors: D2 build order, log check by level, it-pages patch only if step 7 ran, board delete session and the never-delete exception, Keep It doc note, plugin refresh undo |
| 5 (28bd362, confirmation) | Fresh plan reviewer | 1: the failed-step rule didn't undo the failed step itself (a failed step 2 could leave a migrated database under the old binary) | The failed step's own undo runs first; step 1's undo only if step 2 never ran. Minors: optional steps go on after their undo, a no leaves things as they are, notifications need the README switch-on before failing, Keep It's page list excludes this change's pages and names the owner as reader, the PR page after Keep It, the plugin refresh undo in D2 |
| 6 (e9eb86e, confirmation) | Fresh plan reviewer | 0: **No further material findings** | Minors applied: a failed undo stops the chain and backups go only after every read-back passes; the service undo names the saved binary; an optional step's yes covers its undo; the owner switches notifications on; the outcome page is `switch-over-outcome`; the trial line covers a missing skill; a step 4 difference fails step 3 |
| 7 (010dc38, after the owner's fail-forward change) | Fresh plan reviewer | 2: an extension had no way to reach Retire (criteria counted every earlier week); a failed mid-trial reinstall could leave the service down with pages open, inviting a question asked twice | `switch-over-trial`: an extension is judged on its own week and repeats only 2.1–2.3 and 2.8; mid-trial reinstalls only when no page is waiting, and sessions don't re-ask in chat during an outage. Minors: README task drops the going-back paragraph, refresh includes the marketplace update, no "in order", D1.12 settled, a fix from the backup needs a yes, resume at the failed command, the half-switched state accepted |
| 8 (38335a0, confirmation) | Fresh plan reviewer | 3: the reinstall gate counted held answers of ended sessions, which never clear; criterion 2 could fail again on week-1 pages in an extension; an incident could count as fixed before its fix was installed | Gate limited to pages of open sessions and no unattended run, checked just before the stop, held answers of ended sessions don't block, never delete a page to clear it; extensions count only newly seen It pages; an incident stays open until its fix is installed. Minors: task 2.3 and 3.2 match D2 and D4, the trial line says not to re-ask an open page's question, the cut-over's service stop uses the same gate, README rollback pointers dropped |
| 9 (01d69a3, confirmation) | Fresh plan reviewer | 1: the reinstall gate asked whether a page's session is still open, which the page list can't show | The owner checks each Waiting row's session in the Claude app by its label, counting unsure as open, and may answer an ended session's page. Minors: incidents marked fixed only once installed or closed with a reason, extension pages counted from the extension's start, parity notes repeat if open, trial-line wording |
| 10 (1e61d20, confirmation) | Fresh plan reviewer | 1: answering an ended session's page during the gate could start an unattended run that the stop then kills, so an answer could be delivered twice | Such pages are answered only after the reinstall; the last step before the stop is a fresh Running Unattended check. Minors: Claude app or Terminal, the reinstall waits when the gate doesn't hold, the yes is asked in chat, an incident clears when its fix is installed or the owner closes it, extensions count pages first seen that week with a snapshot right before each decision |
| 11 (aa9a345, confirmation) | Fresh plan reviewer | 0: **No further material findings** | Minors applied: the gate's span and the owner's final chat confirmation, the whole gate re-checked before the stop, the seconds-long run window accepted, the last snapshot in task 3.1 |
| Branch review (799bffe, tier T2) | 4 fresh reviewers in parallel | 2: the skill could have a session re-ask in chat a question already on an open page while agent-office is down (3 of 4); "act once per version" read as covering messages and comments too (1 of 4) | f7aca19: the down rule asks in chat only when the question isn't on a page yet and otherwise waits; once per version scoped to Submits on question pages, messages and comments each handled. Minors: page id naming, report state is only `status` and `closed`, board ownership note, duplicate Page Rules line, README install-path check |
| Branch confirmation (f7aca19) | Fresh reviewer | 0: **No further material findings** | Minors applied in 8c86c5a: waiting covers a failed next-round publish and keeps answers made before the outage; the reply line covers reports; tests pin "a second Submit" and "not Submits" |
