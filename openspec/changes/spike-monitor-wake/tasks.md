# Tasks: Spike Monitor Wake

Review tier: T1 throughout (throwaway spike plus a decision record; no product code). Spike checks are manual; each task names the file it writes and the check that proves it. The ring and ack protocol, the state folder, Close, and the round outcomes are defined in `design.md` under Global Constraints.

## 1. Harness and Spike Plugin

Review tier: T1.

- [ ] 1.1 Write `spikes/monitor-wake/.gitignore` (`state/`, `plugin/state_path.txt`) and the harness in `spikes/monitor-wake/harness/` (Python, standard library only): `ring.py <session> <run>-<n> [--count 3 --gap-ms 150]` appends ring lines (with `--count`, ids `<run>-<n>`, `<run>-<n+1>` and so on); `ack.py <run>-<n>` logs the ack; `rounds.py --session <id> --run <run> --n <count> --idle 3 --timeout 10 --out <csv>` waits until 3 s after the session's last Stop in `state/hooks.log`, rings, then writes `run,n,sent_ms,turn_ms,ack_ms,outcome` with `outcome` one of `woke+acked`, `woke-no-ack`, `no-wake`. Check: a dry run with `bell.py` and `ack.py` run by hand and a hand-written hook line gives one `woke+acked` row in `results/dry-run.csv`, and `git status` shows nothing under `state/`
- [ ] 1.2 Write the spike plugin in `spikes/monitor-wake/plugin/`: `.claude-plugin/plugin.json`; `monitors/monitors.json` with one monitor (`when: "always"`) running `bell.py`, which logs the named keys of Global Constraints with its pid and parent pid to `state/monitor-env.log`, then follows its session's doorbell and prints `monitor-wake ring <run>-<n>` per ring, and exits 0 on a ring line `exit`; `hooks/hooks.json` with SessionStart, UserPromptSubmit, PreToolUse and Stop hooks running `log_hook.py`, which appends time, event and session id to `state/hooks.log`. Both scripts read the state folder from `state_path.txt`. Write a one-plugin marketplace in `spikes/monitor-wake/marketplace/`. Check: `claude plugin validate` passes on the plugin and the marketplace
- [ ] 1.3 Set up the scratch folder outside the repo: `CLAUDE.md` telling the test agent to run `python3 <harness>/ack.py <run>-<n>` for each `monitor-wake ring <run>-<n>` line, run `sleep <s>` when asked, and otherwise end its turn; `.claude/settings.local.json` allowing those two commands. Save `claude plugin list` and `claude plugin marketplace list` to `results/plugin-list-before.txt` and `results/marketplace-list-before.txt` (paths shown with `~`), write `plugin/state_path.txt`, then add the marketplace and install the spike plugin at local scope in the scratch folder. Check: `claude plugin list` in the scratch folder shows the spike plugin at local scope, and in the repo doesn't

## 2. Monitor in the Code Tab

Review tier: T1.

- [ ] 2.1 Start a Code-tab session in the scratch folder on the cheapest model, in default permission mode, with the app's session tools. Check: the session's permission mode is recorded in `results/notes.md` (Code Tab) and is default, else the owner is asked to switch it; `state/monitor-env.log` has a line whose session id equals the SessionStart line in `state/hooks.log`, written with no agent action (if the id is unset, follow the `any` doorbell per Global Constraints); `notes.md` records the other keys, the Claude Code version and which user-scope plugins loaded. If no `bell.py` appears within 30 s, run `/reload-plugins` and look again; if there is still none, apply the Early Stop in Global Constraints and tick 2.2 to 3.6 with "Skipped: early stop" (3.5's reopen-runner resume is covered by 4.1)
- [ ] 2.2 Record the permission mode, then run `rounds.py --run cd --n 20` to `results/code-tab-default.csv`. Check: 20 rows; `notes.md` records the outcomes and the `turn_ms` and `ack_ms` ranges; a failed set may be run once more as `--run cd2`, keeping both
- [ ] 2.3 Ask the owner in chat to switch the test session to bypass permission mode, record that the mode now reads bypass, then run `rounds.py --run cb --n 5` to `results/code-tab-bypass.csv`. Check: 5 rows; outcomes in `notes.md`
- [ ] 2.4 Record what the agent receives (the notification text, quoted from the session's transcript with the session id shortened) and what the Code tab shows the owner, in `notes.md` (What Is Seen); then prompt the test session for 3 more turns with no ring and count the monitor notifications in the transcript (re-delivery, #66219). Check: both are described and the re-delivery count is recorded
- [ ] 2.5 Close the session (Close in Global Constraints), then resume it in the Code tab (if Close archived it, unarchive it first and record that). Check: the recorded pid has exited; a new `monitor-env.log` line for the same session id appears with no agent action; the permission mode is recorded and `rounds.py --run cr --n 3` to `results/code-tab-resumed.csv` gives 3 wakes

## 3. Monitor Lifecycle

Review tier: T1.

- [ ] 3.1 `/clear` in the Code-tab session, then ring the new id and the old id. Check: `notes.md` (Lifecycle) records whether the monitor restarted (pids in `monitor-env.log`), which id it follows, and which ring woke the session
- [ ] 3.2 Ring once during a running turn (the test agent runs `sleep 20` on request) and, while idle, `ring.py --count 3 --gap-ms 150`. Check: `results/lifecycle-turns.csv` (`case,rings,turns_started,stops`) counts the turns each case caused, from Stop lines in `hooks.log`
- [ ] 3.3 Ring `exit`, wait 30 s, ring again. Check: `notes.md` records whether Claude Code restarted the monitor, told the agent, or neither
- [ ] 3.4 Start a second Code-tab session in the scratch folder and have the first start a subagent. Check: `ps` shows one `bell.py` per open session and none per subagent; a ring for one session gives an ack from that session id only (`state/acks.txt`); if the `any` doorbell is in use, record that this per-session check can't run and why, and count `bell.py` processes only
- [ ] 3.5 Close both sessions; record switching away as a soft result first, and archiving too if Close hasn't already used it. Check: no `bell.py` is left 10 s after the recorded pids exit (`ps`, in `notes.md`); then `echo "say ok" | claude --resume <id> --print --permission-mode dontAsk --allowedTools "Bash(agent-office:*)"` (D4, criterion 4) in the scratch folder starts no monitor: no new `monitor-env.log` line and no `bell.py` in `ps`
- [ ] 3.6 Per D6, leave a Code-tab session idle at least 60 minutes, record its permission mode, then run `rounds.py --run idle --n 1` to `results/lifecycle-idle.csv`. Check: the row and its outcome in `notes.md`

## 4. Monitor in the Terminal

Review tier: T1.

- [ ] 4.1 Check `command -v tmux` (if it is missing, ask before installing it). Run an interactive `claude` in the scratch folder inside a detached `tmux` session, driven with `send-keys`. Check the monitor started (`monitor-env.log`), run `rounds.py --run t --n 5` to `results/terminal.csv`, `/clear` and ring the new id, then quit with `/exit`; run `claude --resume <id>` in `tmux` and check for a new `monitor-env.log` line with no agent action (criterion 2, resumed); quit again and run the reopen-runner resume from 3.5 (criterion 4). Check: 5 rows; `notes.md` (Terminal) records the start, the `/clear` result, the resumed start, the reopen-runner result, and that no `bell.py` is left 10 s after each exit; the `tmux` session is killed

## 5. Async Rewake Fallback

Review tier: T1. Runs only per D2.

- [ ] 5.1 If groups 2 to 4 show the monitor meets every hard criterion, write "Not run: the monitor met the bar" in `notes.md` (Async Rewake) and tick 5.2 and 5.3 with that note. Otherwise go on. Check: the line, or the runs below
- [ ] 5.2 Replace the monitor with a Stop hook (`async`, `asyncRewake`, a long `timeout`) running `rewake.py`, which waits on the doorbell and exits 2 with `monitor-wake ring <run>-<n>` on stderr; update the marketplace and the plugin and start new sessions (Global Constraints). Run 20 rounds in default mode and 5 in bypass mode in the Code tab, recording the mode at the start of each set, and 5 in the terminal, to `results/rewake-*.csv`. Check: row counts and outcomes in `notes.md`
- [ ] 5.3 For the hook: count `rewake.py` processes after 5 turns (pile-up), the longest wait before Claude Code ends it, whether one is left after Close or starts under the reopen runner's flags, whether a new Code-tab session hangs at its first message and whether a turn hangs at its Stop (the Stop line is written but no next prompt is accepted) (#102635), and whether a ring wakes a Code-tab session that was closed and resumed (#117017). Check: recorded in `notes.md`

## 6. Decide and Record

Review tier: T1.

- [ ] 6.1 Publish an `options` page (`spike-monitor-wake-decision`) with the results against each hard criterion, a recommendation, and the choices: the monitor, the `asyncRewake` hook (if run), or keep the background `wait`. Check: a person-made answer on the current version; then the page's `result` and `closed` are set and the page is deleted
- [ ] 6.2 Write `docs/decisions/0002-wake-without-an-agent-wait.md`: status and date, results tables per mechanism and place (from `results/`), the soft-criteria findings, the inbox socket and channels left out with why (D3), and the owner's pick; add it to the Decision Records table in `docs/decisions/README.md`. Check: every hard criterion has a row per mechanism and place tried, cells skipped by the Early Stop read "Not run: early stop", and `sh scripts/docs/check-links.sh` passes
- [ ] 6.3 Clean up: uninstall the spike plugin and remove its marketplace; archive the test sessions and remove their transcripts folder under `<records folder>/projects/`; delete the scratch folder; delete `spikes/monitor-wake/` in the same commit as the decision record. Check: `claude plugin list` and `claude plugin marketplace list` match the saved lists by name and scope (compared against `git show <earlier commit>:spikes/monitor-wake/results/…`), and `git show --stat` of the decision commit shows `spikes/monitor-wake/` removed
- [ ] 6.4 Update `docs/roadmap.md`: this change's row moves to Done, linking the archive folder and decision 0002; if the owner picked a new mechanism, add a "Wake without an agent-run wait" row (not yet proposed) that names it and notes it covers part of item 4; update the summary. Check: `sh scripts/docs/check-links.sh` passes
- [ ] 6.5 Archive: `openspec archive spike-monitor-wake --yes --skip-specs`. Check: `openspec validate --all --strict` passes

## Acceptance

- `openspec validate --all --strict`
- `sh scripts/docs/check-links.sh`
- `git diff --stat origin/main...HEAD` touches only `docs/` and `openspec/`; `spikes/monitor-wake/` appears only in earlier commits
- `git log -p origin/main..HEAD | grep -cE '/Users/[A-Za-z0-9._-]+/'` prints 0
- `claude plugin list` and `claude plugin marketplace list` match the saved lists by name and scope
