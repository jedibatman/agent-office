# Proposal: Add Claude Code Plugin (M3)

## Why

M1 holds a person's answers until the asking session takes them, but nothing in Claude Code takes them yet. M3 adds the Claude Code side: hooks that hand held answers to the session at the right moments, the background `wait` that wakes an idle open session (decision 0001, owner's pick 12/3/2026), and a skill that teaches agents to publish pages and act on answers.

## What Changes

- **Session tracking:** the service records each session's hook activity and turn state (busy or idle, with a turn that has had no hook for 30 minutes counting as over), and knows which sessions have a `wait` connected. One schema migration adds the turn columns.
- **Socket routes:** `POST /sessions/hook` records a hook event; `GET /sessions/{id}` reports a session's turn, whether it owns pages, its held count and whether a `wait` is connected. `GET /events` takes an optional `session` so a `wait` counts as connected while it listens, and sends a keep-alive every 15 s.
- **CLI:** `agent-office hook <event>` runs one Claude Code hook (SessionStart, UserPromptSubmit, PostToolUse, Stop): it reads the hook's JSON from stdin, records the event, delivers held answers as hook output, and acks them only after that output is written. It never fails a turn: on any error, or if it hasn't started writing by 6 s, it exits 0 with no output. Inside a subagent it delivers nothing. `wait` passes its session to `/events`.
- **Plugin:** a `plugin/` folder with the hook definitions and the `agent-office` skill, and a `.claude-plugin/marketplace.json` at the repo root so it can be installed from the repo.
- **Skill:** how to publish each page type, how to act on answers (matching version, once per answer id, person-made answers only for anything consequential), the background `wait` rule, and the page rules (no secrets or local paths; patch only your own Work row).
- **Wake (from M0):** this change implements the `session-wake` requirements of `add-wake-spike` and updates that delta (the fallback requirement is removed, and SessionStart registers without delivering); both changes are archived together.

## Capabilities

- **New:** `session-tracking`, `claude-code-plugin`.
- **Added to:** `agent-socket-api` (session routes; `/events` names a session), `cli` (`wait` names its session).
- **Modified:** `service-lifecycle` (schema version 2); `cli` (`hook` is exempt from the usual context, timeout and exit codes); `browser-api` (`/api/events` shares the socket stream's 15 s keep-alive, after M2 merged first).
- **Implemented from `add-wake-spike`:** `session-wake`.

## Impact

- Code: `crates/ao-core` (migration `0002`, session tracking), `crates/agent-office` (routes, `hook` command, `wait`), new `plugin/` and `.claude-plugin/marketplace.json`.
- Install (owner decision 12/3/2026): during M3 the plugin is installed only at project scope in one test folder for the acceptance check. M5 installs it for all sessions when It is switched off.
- `/clear` (owner decision 12/3/2026): answers held for the old session id stay with it, as M1 already does; a cleared conversation gets them only by republishing the page, which takes it over.
- Review tier T3: a schema migration, and hooks that run in every session where the plugin is installed.
