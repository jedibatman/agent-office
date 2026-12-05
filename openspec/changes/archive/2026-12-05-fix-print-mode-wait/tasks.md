# Tasks: Stop Background Waits in Unattended Sessions

## 1. Unattended Sessions Get No Endless Wait

Review tier: T2 (reads a new environment variable that changes behaviour).

- [x] 1.1 `crates/agent-office/src/cli/mod.rs`: `unattended()` is true only when `CLAUDE_CODE_SESSION_ATTENDED` is exactly `0`.
- [x] 1.2 `crates/agent-office/src/cli/hook.rs`: SessionStart is quiet, and Stop neither nudges nor adds the restart line, when `unattended()`. Tests in `crates/agent-office/tests/hooks.rs`: `session_start_is_quiet_in_print_mode`, `stop_in_print_mode_delivers_without_wait_line`, `stop_never_nudges_in_print_mode`; `hook_cmd` removes the variable so the other hook tests don't depend on the runner's environment.
- [x] 1.3 `crates/agent-office/src/cli/wait.rs`: without `--timeout`, `wait` exits 3 with code `unattended` before connecting when `unattended()`. Tests in `crates/agent-office/tests/cli.rs`: `wait_refuses_without_timeout_when_unattended` (also with the service stopped), `wait_with_timeout_still_waits_when_unattended`; the CLI tests pin the variable to `1`. The `--timeout` help names the refusal.
- [x] 1.4 `plugin/skills/agent-office/SKILL.md`: the exception and the refusal under "Keep a Wait Running", and the hooks bullet points to it. Test in `crates/agent-office/tests/plugin_files.rs`: `skill_says_no_background_wait_in_print_mode`.

- [x] 1.5 Branch review fixes (see the Review Record in `design.md`): the skill says no background wait with or without `--timeout` and offers a foreground timed wait when the user asks; the base "Skill States the Answer Rules" requirement names the exceptions.

## Acceptance

- [x] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` pass.
- [x] `openspec validate fix-print-mode-wait --strict` passes.
- [x] End-to-end `claude -p` check before and after the fix, recorded in `design.md`.
- [x] Archive on the branch: `openspec archive fix-print-mode-wait --yes`, then `openspec validate --all --strict` passes.
