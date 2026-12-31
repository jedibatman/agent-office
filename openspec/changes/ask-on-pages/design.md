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
- **D4 Agents can read it and not change it.** The socket has a read route only. An agent that could switch it off would make it a suggestion.
- **D5 It fails open.** If the setting can't be read within 3 s, the tool runs. The other way round, a stopped service would leave an agent with no way to ask at all.
- **D6 Which tools ask is a fact about Claude Code, so it lives in `host/claude_code/`.** The service holds only on or off. The matcher in `hooks.json` names the two tools, so no other tool call pays for the hook.
- **D7 The end-of-turn box is refused only when it asks.** It is also how an agent reports, so a recap alone goes through. `actions` count as asking, the app's own Commit and Create PR buttons too: each is a yes to an outward step, which belongs on a page.
- **D8 A table keyed by name, `settings`, not another one-row table.** The next on or off setting then needs no migration. Unattended Reopen stays where it is, since its `on_ms` decides which answers may start a run. The cost is two places for settings.
- **D9 Its own event, `AskOnPagesChanged {on}`.** Adding a field to `SettingChanged` would make the runner look for work each time this setting changes.
- **D10 Nothing in a session nobody attends.** No one would see the card, and a page would wait for a turn that has ended.
- **Q1 Whether SessionStart says so too:** open, on the plan page. The specs and tasks are written for Yes, the recommended answer.

## Global Constraints

- **Migration.** `crates/ao-core/src/migrations/00NN_settings.sql`, plain. `serve-several-agent-hosts` plans 0012, so take the number from `origin/main` just before merging. Exactly:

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

1. An agent can't switch the setting off, since it has no route for that. A question can't get lost, since the check fails open and the refusal names the page route. Tests catch the rest.
2. The hook copies the shape of the ones beside it. The setting doesn't copy Unattended Reopen's table (D8).
3. The name of the app's tool takes judgment: if the app renames it, the check stops without a word. The binding page lists it as a limit, and the acceptance check uses the real tool.

## Assumptions to Test First (Task 0.1)

Claude Code's docs don't say, so a scratch session finds out before any code:

1. A `PreToolUse` hook gets the whole `tool_input` of an MCP tool. If not, the end-of-turn box can't be told from a plain recap: stop and ask the owner.
2. A refusal holds in bypass permissions mode, which the owner uses. If not, stop and ask the owner.
3. Whether a session that is already open picks up new plugin hooks. If not, the release notes and the guide say to start a new one.

## Risks

- **An update with a migration can't be put back by itself.** If the new build can't start, the start guard leaves it and says so. Releasing this together with `serve-several-agent-hosts`, which also has a migration, makes that one release and not two.
- **Every turn's end runs one more short command** for the end-of-turn box, also while the setting is off.

## Ordering and Overlap

Checked 12/31/2026.

| Branch | Overlap | What to Do |
|---|---|---|
| `feat/support-codex` | Migration 0012; `hook.rs`, `host/mod.rs`, the agent-host contract page | Whichever lands second merges `main` and rechecks its number. Codex gets no question check here |
| `feat/separate-yes-no-from-choices` | `SKILL.md`, `agent_api.rs` | Different sections |
| `feat/change-page-type` | `agent_api.rs`, `SKILL.md` | Different sections |

## Review Focus

- With the setting off, every hook's output is byte for byte as today.
- No path refuses a tool when the setting couldn't be read.
- No agent-facing route or command changes the setting.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
