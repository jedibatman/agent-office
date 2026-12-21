# Tasks: Spike Session Push

Review tier: T1 throughout (throwaway spike plus a decision record; no product code). Checks are manual; each task names the file it writes and the check that proves it. The message, outcomes, Close, permission mode and token rules are in `design.md` under Global Constraints; the use cases U0 to U9 are under Use Cases.

## 1. Harness and Spike Plugin

Review tier: T1.

- [ ] 1.1 Write `spikes/session-push/.gitignore` (`state/`, `plugin/state_path.txt`) and the harness in `spikes/session-push/harness/` (Python, standard library only): `listen.py <socket>` binds a Unix socket and appends every line it receives, with a timestamp, to `state/listen.log`; `push.py <session> <run>-<n> [--address <path>]` reads `state/inbox/<session>.json` (or uses `--address`), connects, sends the auth line and the message in the format U0 recorded, and logs `sent_ms` and any reply or error to `state/push.log` with the token masked; `ack.py <run>-<n>` logs the ack; `tries.py --session <id> --case <u> --tries 3 --idle 3 --timeout 10 --out <csv>` waits until 3 s after the session's last Stop in `state/hooks.log`, pushes, and writes `case,try,sent_ms,turn_ms,ack_ms,outcome`. Check: a dry run with `listen.py` as the receiver and a hand-written hook line gives one row in `results/dry-run.csv`; `grep -r <token-prefix> results/` finds nothing; `git status` shows nothing under `state/`
- [ ] 1.2 Write the spike plugin in `spikes/session-push/plugin/`: `.claude-plugin/plugin.json`; `hooks/hooks.json` with SessionStart, UserPromptSubmit, PreToolUse and Stop hooks running `log_hook.py`, which appends time, event, session id and host session id to `state/hooks.log` and writes `{socket, token, host_session_id, updated_ms}` to `state/inbox/<session>.json` with mode 0600; `monitors/monitors.json` with one monitor (`when: "always"`) running `bell.py`, which only logs its start (pid, parent pid, session id) to `state/monitor-env.log` and then sleeps. Both scripts read the state folder from `state_path.txt`. Write a one-plugin marketplace in `spikes/session-push/marketplace/`. Check: `claude plugin validate` passes on the plugin and the marketplace
- [ ] 1.3 Set up the scratch folder outside the repo: `CLAUDE.md` telling the test agent to run `python3 <harness>/ack.py <run>-<n>` for each message `ring <run>-<n>`, to run `sleep <s>` or send a message when the driving session asks, and otherwise end its turn; `.claude/settings.local.json` allowing those commands. Save `claude plugin list` and `claude plugin marketplace list` to `results/plugin-list-before.txt` and `results/marketplace-list-before.txt` (paths shown with `~`), write `plugin/state_path.txt`, then add the marketplace and install the spike plugin at local scope in the scratch folder. Check: `claude plugin list` in the scratch folder shows the spike plugin at local scope, and in the repo doesn't

## 2. Format and Code Tab

Review tier: T1.

- [ ] 2.1 Start a Code-tab session in the scratch folder on Opus 5.5 with the app's session tools, and record its permission mode (default, else ask the owner to switch it). Check: `state/inbox/<session>.json` exists with a socket path and a host session id equal to the app's id for the session; `results/notes.md` (Code Tab) records the Claude Code version and which user-scope plugins loaded
- [ ] 2.2 U1: after the session's first Stop, wait 30 s and look for `bell.py` in `ps` and a line in `state/monitor-env.log`. Check: `notes.md` (Monitor) records whether a monitor started
- [ ] 2.3 U0: run `listen.py` on a socket in `state/`, then ask the test session to send one message to that socket's address (`uds:<path>`) with its own messaging tool. Check: `notes.md` (Format) records the lines `listen.py` received, with the token and ids masked; if the session can't address the socket, record that, mark U2 to U7 "Not run: format unknown", and go on to group 5
- [ ] 2.4 U2: `tries.py --case u2 --tries 3` to `results/u2.csv`. Check: 3 rows, outcomes and the `turn_ms` range in `notes.md`
- [ ] 2.5 U9: record the text and sender label the agent received in U2 (quoted from the session's transcript, ids shortened) and what the Code tab showed. Check: recorded in `notes.md` (What Is Seen)
- [ ] 2.6 U5: ask the test session to run `sleep 20`, push once while it runs. Check: `results/u5.csv` and `notes.md` record whether it was read between tool calls, started a second turn, or was lost
- [ ] 2.7 U3: ask the owner in chat to switch the test session to bypass mode, record that it reads bypass, then `tries.py --case u3 --tries 3` to `results/u3.csv`. Check: 3 rows; for a `held` outcome, `notes.md` records what the app shows and that nothing was approved or changed to get past it

## 3. Address Life and Closed Sessions

Review tier: T1.

- [ ] 3.1 U6 in the Code tab: `/clear`, then compare `state/inbox/` before and after; push to the new address (3 tries) and once to the old one; then Close the session, resume it (unarchive first if Close archived it), and do the same. Check: `results/u6.csv` and `notes.md` (Address Life) record whether the address and token changed each time, the new-address outcomes, and whether the old address failed within 2 s
- [ ] 3.2 U7: Close a test session, then push to its last address. Check: `results/u7.csv` records the error and the time to fail; `notes.md` (Closed Session) records that nothing waited

## 4. Terminal

Review tier: T1.

- [ ] 4.1 Check `command -v tmux` (ask before installing it if missing). Run an interactive `claude` on Opus 5.5 in the scratch folder inside a detached `tmux` session, driven with `send-keys`, in default mode. U4: `tries.py --case u4 --tries 3` to `results/u4.csv`. Then U6 in the terminal: `/clear` and push to the new address, `/exit`, `claude --resume <id>` in `tmux` and push to the reported address, `/exit` again. Check: `results/u4.csv` has 3 rows; `notes.md` (Terminal) records each outcome and address change; the `tmux` session is killed

## 5. Desktop Messaging

Review tier: T1.

- [ ] 5.1 U8: with a Code-tab test session idle in bypass mode (ask the owner to switch it if needed), the driving session messages it by desktop id with the app's session tools, 3 times, each `ring u8-<n>`; then the same with the session in default mode. Check: `results/u8.csv` has 6 rows with outcomes; `notes.md` (Desktop Messaging) records the sender label the agent saw and anything the app showed

## 6. Decide and Record

Review tier: T1.

- [ ] 6.1 Publish an `options` page (`spike-session-push-decision`) with each use case's result, what direct push and surgical reconnect would each need, any `held` result with the `crossSessionInbound: accept` question and its security cost, and a recommendation. Check: a person-made answer on the current version; then the page's `result` and `closed` are set and the page is deleted
- [ ] 6.2 Write `docs/decisions/0002-wake-by-session-push.md`: status and date, a results table per use case and place (from `results/`), the format and the address life as seen, the owner's pick, and what the follow-up must guard against; add it to the Decision Records table in `docs/decisions/README.md`. Check: every use case has a row per place tried or a "Not run" reason, and `sh scripts/docs/check-links.sh` passes
- [ ] 6.3 Clean up: uninstall the spike plugin and remove its marketplace; archive the test sessions and remove their transcripts folder under `<records folder>/projects/`; delete the scratch folder and `state/` (which holds the tokens); delete `spikes/session-push/` in the same commit as the decision record. Check: `claude plugin list` and `claude plugin marketplace list` match the saved lists by name and scope (compared against `git show <earlier commit>:spikes/session-push/results/…`); `crossSessionInbound` is absent from the owner's user settings as before; `git show --stat` of the decision commit shows `spikes/session-push/` removed
- [ ] 6.4 Update `docs/roadmap.md`: this change's row moves to Done, linking the archive folder and decision 0002; add the follow-up the owner picked (not yet proposed); keep the rows for the listening display and the "Open in Claude" link; update the summary. Check: `sh scripts/docs/check-links.sh` passes
- [ ] 6.5 Archive: `openspec archive spike-session-push --yes --skip-specs`. Check: `openspec validate --all --strict` passes

## Acceptance

- `openspec validate --all --strict`
- `sh scripts/docs/check-links.sh`
- `git diff --stat origin/main...HEAD` touches only `docs/` and `openspec/`; `spikes/session-push/` appears only in earlier commits
- `git log -p origin/main..HEAD | grep -cE '/Users/[A-Za-z0-9._-]+/'` prints 0, and no commit holds a messaging token
- `claude plugin list` and `claude plugin marketplace list` match the saved lists by name and scope; the owner's user settings are unchanged
