# Design: Keep Questions on Pages

A setting in agent-office that makes Claude Code refuse two question tools and send the agent to a page. An implementer needs only this folder, the repo and `AGENTS.md`.

## Context

- The plugin's four hooks run `agent-office hook <event>` and always exit 0. Claude Code's `PreToolUse` hook runs before a tool and can refuse it with a reason the agent reads.
- The one owner setting today, Unattended Reopen, has its own one-row table, a browser route the menu posts to, and a read-only card in Settings.
- The skill already says to follow the owner's instructions over "stay in chat" for a single yes or no (`follow-owner-on-page-rule`).

## Goals and Non-Goals

**Goals.** With the setting on, the two tools can't put a question to the owner while agent-office runs. With it off, nothing changes for anyone.

**Non-goals.** Judging whether chat text holds a question. Plan approval cards (`ExitPlanMode`), permission prompts, and the app's cards that offer a new session: none is a question the agent wrote for the owner, and refusing one would block the work. Other agent hosts.

## Decisions

- **D1 It covers both tools** (owner, 12/31/2026): `AskUserQuestion` and `mcp__ccd_turn__wrap_up`.
- **D2 It starts off** (owner, 12/31/2026).
- **D3 The menu switches it, and Settings shows it.** This is how Unattended Reopen works, and the owner placed controls in the menu bar app. It needs no confirm dialog, since turning it on gives an agent no new power.
- **D4 No agent route or command changes it.** The socket can only read it. This guards against forgetting, not against an agent set on getting round it: one runs as the owner, so it could pair as a browser or stop the service ([concepts.md](../../../../docs/architecture/concepts.md)). A confirm on turning it off would be one more click for the owner and close none of those ways.
- **D5 It fails open.** If the setting can't be read within 3 s, the tool runs. The other way round, a stopped service would leave an agent with no way to ask at all.
- **D6 Which tools ask is a fact about Claude Code, so it lives in `host/claude_code/`.** The service holds only on or off. The matcher in `hooks.json` names the two tools, so no other tool call pays for the hook.
- **D7 The end-of-turn box is refused only when it asks.** It is also how an agent reports, so a recap alone goes through. `actions` count as asking, the app's own Commit and Create PR buttons too: each is a yes to an outward step, which belongs on a page. `blocked` without either goes through: it says the agent waits, often on a page, and asks nothing. The cost is that a question written into the recap gets through too. Seeing that happen often would change this.
- **D8 A table keyed by name, `settings`, not another one-row table.** The next on or off setting then needs only a row, not a table and code of its own. Unattended Reopen stays where it is, since its `on_ms` decides which answers may start a run. The cost is two places for settings.
- **D9 Its own event, `AskOnPagesChanged {on}`.** Adding a field to `SettingChanged` would make the runner look for work each time this setting changes.
- **D10 Nothing in a session nobody attends.** No one would see the card, and a page would wait for a turn that has ended.
- **D11 A subagent's question is refused too,** and told to go back to the agent that started it. The hook checks before the early return the other hooks make for a subagent.
- **D12 SessionStart reads the setting last, for at most 1 s or the time left before the hook's write limit, whichever is less,** on its own error path, so it can never cost a session the advice to keep a wait.
- **D13 SessionStart says so too** (Q1; owner, 12/31/2026). It reaches questions typed in plain chat, which a refusal can't, and lets the setting stand on its own without a rule in the owner's instructions. The cost is one sentence in every attended session while the setting is on.

## Global Constraints

- **Migration.** `crates/ao-core/src/migrations/0014_settings.sql`, plain. `serve-several-agent-hosts` merged 12/31/2026 with 0012 and `change-page-type` with 0013, so this is 0014, and the `service-lifecycle` delta is written for 14. Take the number from `origin/main` again just before merging. If another migration landed first, renumbering isn't enough, since a MODIFIED requirement replaces the whole text: copy each one again from `openspec/specs/service-lifecycle/spec.md`, change the versions in the copy, and add as MODIFIED any migration requirement added since that names the schema version. Exactly:

  ```sql
  CREATE TABLE settings (
      name       TEXT PRIMARY KEY,
      is_on      INTEGER NOT NULL CHECK (is_on IN (0, 1)),
      changed_ms INTEGER NOT NULL
  ) STRICT;

  INSERT INTO settings (name, is_on, changed_ms) VALUES ('ask_on_pages', 0, 0);
  ```

- **Names.** Owner-facing: Keep Questions on Pages. In code and JSON: `ask_on_pages`; in the route: `ask-on-pages`.
- **Matcher.** `AskUserQuestion|mcp__ccd_turn__wrap_up`, timeout 10 like the others.
- **Reason text.** "agent-office: the owner keeps questions on pages (Keep Questions on Pages is on). Publish this as an agent-office page, a single yes or no included, and give its link. Ask in plain words in chat only if agent-office can't be reached or the owner asked to be asked there. A subagent hands the question back to the agent that started it." For `wrap_up` it goes on: " Then call wrap_up again with the recap alone."
- **SessionStart line.** "agent-office: the owner keeps questions on pages. Put every question to them on an agent-office page, a single yes or no included, not in chat."
- **Logs.** On or off and the route only. Never a tool's input.

## Interfaces

| Group | Consumes | Produces |
|---|---|---|
| 1 Store | nothing | `Store::ask_on_pages()`, `Store::set_ask_on_pages(on, now_ms)`, `Event::AskOnPagesChanged { on }` |
| 2 Routes | group 1 | `GET /settings` (socket), `POST /api/settings/ask-on-pages`, `ask_on_pages` in `GET /api/settings` |
| 3 Hook | `GET /settings` | `agent-office hook pre-tool-use`, the SessionStart line, the skill text |
| 4 Screens | the browser routes, the event | the Settings card, the menu item |

## Mistakes Ruled Out

1. An agent can't switch the setting off by mistake, since it has no route or command for that. A question can't get lost, since the check fails open and the refusal names the page route. Tests catch the rest.
2. The hook copies the shape of the ones beside it. The setting doesn't copy Unattended Reopen's table (D8).
3. The name of the app's tool takes judgment: if the app renames it, the check stops without a word. The binding page lists it as a limit, and the acceptance check uses the real tool.

## Assumptions to Test First (Task 0.1)

A scratch session finds out before any code. It has to be a desktop app session, since `wrap_up` exists only there.

1. A `PreToolUse` hook gets the whole `tool_input` of an MCP tool. The docs only imply it. If not, the end-of-turn box can't be told from a plain recap: stop and ask the owner.
2. A refusal of either tool holds in bypass permissions mode, which the owner uses. The [hooks guide](https://code.claude.com/docs/en/hooks-guide) says so for every mode. If not, stop and ask the owner.

**Result, 12/31/2026: both hold.** A desktop app session in bypass permissions mode ran the three calls in a scratch folder. The hook got the whole `tool_input` each time: the card's questions and options; `recap`, `ask` and `actions`; and `recap` alone. The card and the `wrap_up` with an `ask` were refused, and the agent read the reason (after `PreToolUse:<tool> hook error: `). The recap alone went through.

Known from the docs: a session that is already open loads the plugin's new hook only after `/reload-plugins` or in a new session. The guide and the release notes say so (task 5.1).

## Hands-On Check (Task 6.2)

**Passed, 12/31/2026,** in the desktop app, attended, in bypass permissions mode. The scratch folder's hook ran this branch's binary against a throwaway service. The setting was switched in that service's database; the browser route that the menu uses has its own tests.

| Service | Question Card | `wrap_up` With a Question | `wrap_up` With a Recap Alone |
|---|---|---|---|
| On | Refused, live | Refused, live | Went through, live |
| Off | Let through, from a replay of the live call | Went through, live | Not tried again |
| Stopped | Let through, from a replay of the live call | Went through, live | Went through, live |

With the setting off or the service stopped, a live card would have waited for the owner, so the hook was given the recorded call. The agent read the refusal and called `wrap_up` again with the recap alone, as it had been told to. Not covered: the menu item in the real menu bar, and the plugin as installed. Both wait on a release.

## Risks

- **An update with a migration can't be put back by itself.** If a new build can't start after the migration ran, the start guard can't bring the old app back, and says so. (A migration that itself fails changes nothing, and then the old app does come back.) Releasing this together with `serve-several-agent-hosts` and `change-page-type`, which also have migrations, makes that one release and not three.
- **Every turn's end runs one more short command** for the end-of-turn box, also while the setting is off.

## Ordering and Overlap

Checked 12/31/2026.

| Branch | Overlap | What to Do |
|---|---|---|
| `feat/support-codex` | Merged 12/31/2026 with migration 0012 | Merged into this branch; the `service-lifecycle` delta was copied again. Codex gets no question check here |
| `feat/change-page-type` | Merged 12/31/2026 with migration 0013; also `agent_api.rs`, `browser_api.rs`, `SKILL.md` | Merged into this branch after the archive: the migration became 0014, and the specs and this delta were redone for it |

## Review Focus

- With the setting off, every hook's output is byte for byte as today.
- No path refuses a tool when the setting couldn't be read.
- No agent-facing route or command changes the setting.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| 1, plan, 12/31/2026 | A fresh reviewer | No `service-lifecycle` delta for the migration; "an agent can't switch it off" was false; subagents left open; a failed read could cost SessionStart its wait advice; `blocked` left open; the hands-on checks couldn't be run as written | The delta added; D4, D7 and Mistakes Ruled Out corrected; D11 and D12 added, each with a test; the setup for both checks written into the tasks. The minor points are taken too |
| 2, confirmation, 12/31/2026 | The same reviewer | If the agent-hosts change lands first, renumbering alone would delete its columns from the `service-lifecycle` spec | Migration, task 0.2 and the overlap row say to copy the requirements again. Three minor points taken |
| 3, confirmation, 12/31/2026 | The same reviewer | No further material findings | None |
| Group 1, store, 12/31/2026 | A fresh reviewer | No material findings | D8 corrected: a later setting still needs a small migration for its row. A misplaced test comment moved |
| Group 2, routes, 12/31/2026 | A fresh reviewer | No material findings | `settings_route_reports_a_failed_read` added, shown failing when a failed read is reported as off |
| Group 4, screens, 12/31/2026 | A fresh reviewer | No material findings | The card's description no longer claims to stop a question written into a recap. Two tests now cover the description and the menu item's state during the other setting's dialog, each shown failing on wrong code |
| Group 3, hook, 12/31/2026 | A fresh reviewer | No material findings | Two tests added, each shown failing on wrong code: the time left at SessionStart, and an `ask` that isn't text. 194 cases gave the same output as before with the setting off |
| Branch, T3, 12/31/2026 | Six fresh reviewers, each over the whole branch | No material findings | The spec now says that SessionStart still writes its lines when only the settings read fails, in three requirements that said otherwise (found by five of the six). Group 3's timing test for the time left failed once in 66 runs under load, so a unit test of the calculation replaces it. The hook's help line, the two component contracts, the hook flow, the guide (switching off) and task 6.1 say what is true |
| Confirmation, fixes and archive, 12/31/2026 | A fresh reviewer | No further material findings | The security page states the SessionStart exception too |
| Confirmation, merge of `main` with migration 0013, 12/31/2026 | A fresh reviewer | No further material findings | None. Every check was run again on the merge |
