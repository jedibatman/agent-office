# Design: Stop Background Waits in Unattended Sessions

## Context

See the proposal for the reproduction. Reopened runs already get no wait advice, because the service reports `run_open` for their session. A plain `claude -p` session has no run, so it needs its own signal.

## Decisions

- **D1. The signal is `CLAUDE_CODE_SESSION_ATTENDED`, exactly `0` (12/5/2026).** Claude Code sets it in every session: `0` in `claude -p` (it overrides an inherited `1`), `1` in the Code tab and in an interactive terminal session (checked with a SessionStart hook in a terminal `claude`, Claude Code 2.1.337). Hooks and Bash commands both see it. It isn't in Claude Code's public docs, so an unset or other value counts as attended: if Claude Code ever drops it, behaviour falls back to today's. Rejected: `CLAUDE_CODE_ENTRYPOINT` (`sdk-cli` in `claude -p`, but children inherit the parent's value, and the Code tab uses an SDK entry point too); the `kind` in `~/.claude/sessions/<pid>.json` (it reads `interactive` for `claude -p` as well).
- **D2. `wait` refuses rather than only the skill advising (12/5/2026).** The end-to-end check showed an agent still starting a background wait with only the hook and skill changes. A refusal ends that task at once, and its detail tells the agent what to do instead. Exit 3 with a `{code, detail}` on stderr follows the CLI's existing local refusals (`too_large` before anything is sent).
- **D3. `--timeout` still waits (12/5/2026).** A bounded wait ends by itself, and it keeps a foreground wait usable when the user asks a `claude -p` agent to wait for an answer within its turn, and in scripted or test sessions (the M4 check used one). Background waits are off with or without it: restarted timed waits would keep the session alive in slices, so the skill and the refusal detail say not to start one either way.
- **D4. The hooks treat an unattended session like an open run (12/5/2026):** SessionStart quiet, no nudge, no restart line. Answers still reach the agent through the hooks and `take` while its turn runs. The trade-off: in `claude -p`, an answer that arrives after the turn ends stays held until the session is resumed, or until a run reopens it if its page asked for unattended reopen and the setting is on. Before, such a session woke for it, but never exited.

## Global Constraints

- Variable name: `CLAUDE_CODE_SESSION_ATTENDED`; unattended only when its value is exactly `0`.
- Refusal: exit 3, stderr `{"code": "unattended", "detail": …}`, nothing on stdout, no `/events` connection.

## Review Focus

- Interactive sessions must see no change (unset and `1`).
- Tests must not depend on the variable in the environment that runs them.

## Acceptance

- `cargo test -p agent-office --test hooks --test cli --test plugin_files` pass.
- End-to-end (12/5/2026, throwaway service on a temporary home, `claude -p --model haiku --plugin-dir plugin`, prompt: publish one options page, then do what the skill says): before the fix, a background `wait` started and the process was still running after 120 s; after it, the agent's background `wait` was refused, it ran `take` and ended, and the process exited 0 after 16 s. No processes were left over.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 | T2 branch review, 4 parallel reviewers (no verifier: no Important findings) | 0. Minor, convergent: the terminal value was unchecked (4 of 4; now checked: `1`); the refusal test didn't prove "before connecting" (4 of 4); the skill hinted at `--timeout` as a way round (3 of 4); `wait --help` (2 of 4); PR draft linked the archive before it existed (4 of 4). Single: the base skill rule had no exception; the `-p` trade-off undocumented; a `-p` user asking to wait | Terminal recorded in D1; refusal also tested with the service stopped (exit 3, not 4); skill and refusal say no background wait with or without `--timeout`, plus a foreground timed wait when asked; help text; D3, D4; base rule modified; archive task added. Roadmap row not added: another change owns `docs/roadmap.md` edits today |
