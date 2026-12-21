# Tasks: Spike Session Push

Review tier: T1 throughout (throwaway spike plus a decision record; no product code). Checks are manual; each task names the file it writes and the check that proves it. The message, outcomes, Close, permission mode and token rules are in `design.md` under Global Constraints; the use cases U0 to U9 are under Use Cases.

## 1. Harness and Spike Plugin

Review tier: T1.

- [x] 1.1 Write `spikes/session-push/.gitignore` (`state/`, `plugin/state_path.txt`, `__pycache__/`) and the harness in `spikes/session-push/harness/` (Python, standard library only): `listen.py <socket>` binds a Unix socket and appends every line it receives, with a timestamp, to `state/listen.log`; `push.py <session> <run>-<n> [--address <path>] [--linger <s>]` reads `state/inbox/<session>.json` (or uses `--address`), connects, sends only the auth line and the message, shaped by `state/format.json`, never a permission class, sender name or reply address, logs `sent_ms` and any reply or error to `state/push.log` with no token, and with `--linger` stays alive that long after sending; `self_post.py <run>-<n>` forks into the background and returns at once; the child waits 5 s, posts the auth line and `ring <run>-<n>` to `$CLAUDE_CODE_MESSAGING_SOCKET` with `$CLAUDE_CODE_MESSAGING_TOKEN`, and exits (for U0a); `scan.py` checks `git log -p origin/main..HEAD` and every file `git ls-files --cached --others --exclude-standard spikes/` lists against every token in `state/tokens.txt` and prints only a count; `ack.py <run>-<n>` logs the ack; `tries.py --session <id> --case <u> --tries 3 [--linger <s>] --idle 3 --timeout 10 --out <csv>` waits until 3 s after the session's last Stop in `state/hooks.log`, pushes, and writes `case,shape,try,sent_ms,turn_ms,ack_ms,outcome,receiver_mode,sender_mode` (it also writes `woke-slow` for a turn after the 5 s bar, `send-error` when the push fails and `not-idle` when the session never went idle; `held` and `refused` are edited in from what the app shows). Write a placeholder `state/format.json` (plain text after the auth line). Check: a dry run with `listen.py` as the receiver and a hand-written hook line gives one row in `results/dry-run.csv`; with a dummy token in `tokens.txt`, `scan.py` prints 0, then 1 after the token is written to an unignored temp file under `spikes/`, then 0 once that file is deleted; `git status` shows nothing under `state/`
- [x] 1.2 Write the spike plugin in `spikes/session-push/plugin/`: `.claude-plugin/plugin.json`; `hooks/hooks.json` with SessionStart, UserPromptSubmit, PreToolUse and Stop hooks running `log_hook.py`, which appends time, event, session id, host session id and the first 8 characters of the token's sha256 to `state/hooks.log`, writes `{socket, token, host_session_id, updated_ms}` to `state/inbox/<session>.json` and appends a token it hasn't seen to `state/tokens.txt`, both with mode 0600; `monitors/monitors.json` with one monitor (`when: "always"`) running `bell.py`, which only logs its start (pid, parent pid, session id) to `state/monitor-env.log` and then sleeps. Both scripts read the state folder from `state_path.txt`. Write a one-plugin marketplace at `spikes/session-push/.claude-plugin/marketplace.json` with the source `./plugin` (relative sources must start with `./` and may not contain `..`). Check: `claude plugin validate` passes on the plugin and the marketplace
- [x] 1.3 Set up the scratch folder outside the repo: `CLAUDE.md` telling the test agent to run `python3 <harness>/ack.py <run>-<n>` for each message `ring <run>-<n>`, to run `sleep <s>`, `self_post.py` or send a message when the driving session asks, never to start `agent-office wait`, and otherwise end its turn; `.claude/settings.local.json` allowing those commands. Save `claude plugin list` and `claude plugin marketplace list` to `results/plugin-list-before.txt` and `results/marketplace-list-before.txt` (paths shown with `~`) and the sha256 of `~/.claude/settings.json` to `results/user-settings-before.sha256`, write `plugin/state_path.txt`, then from the scratch folder run `claude plugin marketplace add --scope local` and `claude plugin install --scope local`. Check: `claude plugin list` in the scratch folder shows the spike plugin at local scope, and in the repo doesn't; the settings sha256 is unchanged

## 2. Format and Code Tab

Review tier: T1.

- [x] 2.1 Start a Code-tab session in the scratch folder on Opus 5.5 with the app's session tools, and record its permission mode (default, else ask the owner to switch it). Check: `state/inbox/<session>.json` exists with a socket path and a host session id equal to the app's id for the session; `results/notes.md` (Code Tab) records the Claude Code version and which user-scope plugins loaded
- [x] 2.2 U1: after the session's first Stop, wait 30 s and look for `bell.py` in `ps` and a line in `state/monitor-env.log`. Check: `notes.md` (Monitor) records whether a monitor started
- [x] 2.3 U0a: ask the test session to run `self_post.py u0-1` from its Bash and end its turn; check whether a new turn starts after the 5 s and acks. If it does, keep the placeholder format. Otherwise U0b: run `listen.py` on a socket in `state/`, ask the test session to send one message to `uds:<path>` with its own messaging tool, write the format to `state/format.json` (auth line and text only, per No Impersonation), and send one `push.py` message to `listen.py` to check it. Check: `notes.md` (Format) records which of U0a or U0b gave the format, the captured fields with tokens and ids masked, and the fields left out; if neither works, mark U2 to U7 "Not run: format unknown" and go on to group 5
- [x] 2.4 U2: `tries.py --case u2 --tries 3`, once exiting and once with `--linger 30`, to `results/u2.csv`. Check: 6 rows; outcomes per shape and the `turn_ms` range in `notes.md`
- [x] 2.5 U9: record the text and sender label the agent received in U2 (quoted from the session's transcript, ids shortened) and what the Code tab showed. Check: recorded in `notes.md` (What Is Seen)
- [x] 2.6 U5: ask the test session to run `sleep 20`, push once while it runs. Check: `results/u5.csv` and `notes.md` record whether it was read between tool calls, started a second turn, or was lost
- [x] 2.7 U3: ask the owner in chat to switch the test session to bypass mode, record that it reads bypass, then `tries.py --case u3 --tries 3` in both shapes to `results/u3.csv`. Check: 6 rows; for a `held` outcome, `notes.md` records what the app shows and that nothing was approved or changed to get past it, and the session is closed and not reused (start a fresh one for the next shape)

## 3. Address Life and Closed Sessions

Review tier: T1.

- [x] 3.1 U6 in the Code tab, in each sender shape that passed U3 (or U2 if U3 held both), recorded in `shape`: `/clear`, then compare `state/inbox/` before and after; push to the new address (3 tries) and once to the old one; then Close the session, resume it (unarchive first if Close archived it), and do the same. Check: `results/u6.csv` and `notes.md` (Address Life) record whether the address and the token's sha256 prefix changed each time, the new-address outcomes, and, where the address changed, whether the old one failed within 2 s; `scan.py` prints 0
- [x] 3.2 U7: Close a test session, then push to its last address in the same shapes as 3.1. Check: `results/u7.csv` records the error and the time to fail; `notes.md` (Closed Session) records that nothing waited

## 4. Terminal

Review tier: T1.

- [x] 4.1 Check `command -v tmux` (ask before installing it if missing). Run an interactive `claude` on Opus 5.5 in the scratch folder inside a detached `tmux` session, driven with `send-keys`, in default mode. U4: `tries.py --case u4 --tries 3` in the same shapes as 3.1 to `results/u4.csv`. Then U6 in the terminal: `/clear` and push to the new address, `/exit`, `claude --resume <id>` in `tmux` and push to the reported address, `/exit` again. Check: `results/u4.csv` has 3 rows per shape; `notes.md` (Terminal) records each outcome and address change; the `tmux` session is killed

## 5. Desktop Messaging

Review tier: T1.

- [x] 5.1 U8: record the driving session's own permission mode as `sender_mode`. With a fresh Code-tab test session idle in default mode, the driving session messages it by desktop id with the app's session tools, 3 times, each `ring u8-<n>`; then ask the owner to switch it to bypass and do the same. Check: `results/u8.csv` has 6 rows with both modes and outcomes; `notes.md` (Desktop Messaging) records the sender label the agent saw, anything the app showed, and that the result holds for senders in the recorded mode

## 6. Decide and Record

Review tier: T1.

- [x] 6.1 Publish an `options` page (`spike-session-push-decision`) with each use case's result, what direct push and surgical reconnect would each need, the third outcome (keep the background wait), any `held` result with the `crossSessionInbound: accept` question and its security cost (D9), and a recommendation. Check: a person-made answer on the current version; then the page's `result` and `closed` are set and the page is deleted
- [ ] 6.2 Write `docs/decisions/0002-wake-by-session-push.md`: status and date, a results table per use case and place (from `results/`), the format and the address life as seen, the owner's pick, and what the follow-up must guard against; add it to the Decision Records table in `docs/decisions/README.md`. Check: every use case has a row per place tried or a "Not run" reason, and `sh scripts/docs/check-links.sh` passes
- [ ] 6.3 Clean up: run `scan.py` (prints 0) before anything is deleted; stop any `listen.py` or `bell.py` by its PID; uninstall the spike plugin and remove its marketplace; archive the test sessions and remove their transcripts folder under `<records folder>/projects/`; delete the scratch folder and `state/` (which holds the tokens); delete `spikes/session-push/` in the same commit as the decision record. Check: `pgrep -f 'listen.py|bell.py'` finds nothing; `claude plugin list` and `claude plugin marketplace list` match the saved lists by name and scope (compared against `git show <earlier commit>:spikes/session-push/results/…`); the sha256 of `~/.claude/settings.json` matches `user-settings-before.sha256`, or, if the desktop app changed the file, the changed keys are listed in `notes.md` and none was the spike's; `git show --stat` of the decision commit shows `spikes/session-push/` removed
- [ ] 6.4 Update `docs/roadmap.md`: this change's row moves to Done, linking the archive folder and decision 0002; add the follow-up the owner picked (not yet proposed); keep the rows for the listening display and the "Open in Claude" link; update the summary. Check: `sh scripts/docs/check-links.sh` passes
- [ ] 6.5 Archive: `openspec archive spike-session-push --yes --skip-specs`. Check: `openspec validate --all --strict` passes

## Acceptance

- `openspec validate --all --strict`
- `sh scripts/docs/check-links.sh`
- `git diff --stat origin/main...HEAD` touches only `docs/` and `openspec/`; `spikes/session-push/` appears only in earlier commits
- `git log -p origin/main..HEAD | grep -cE '/Users/[A-Za-z0-9._-]+/'` prints 0, and `scan.py` printed 0 in 6.3, before `state/` was deleted
- `claude plugin list` and `claude plugin marketplace list` match the saved lists by name and scope; the sha256 of `~/.claude/settings.json` matches the one saved in 1.3, or any change is listed in `notes.md` and none is the spike's
