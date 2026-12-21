# Tasks: Spike Monitor Wake

Review tier: T1 throughout (throwaway spike plus a decision record; no product code). Spike checks are manual; each task names the file it writes and the check that proves it.

## 1. Harness and Spike Plugin

Review tier: T1.

- [ ] 1.1 Write `spikes/monitor-wake/harness/ring.py`, `ack.py` and `rounds.py` (Python, standard library only): `ring.py <session> <n>` appends `ring <n> <sent_ms>` to `doorbells/<session>.txt`; `ack.py <n>` appends `<n> <received_ms>` to `acks.txt`; `rounds.py --session <id> --n <count> --idle 3 --timeout 10 --out <csv>` waits until 3 s after the session's last logged Stop, rings, waits for the ack and writes `n,sent_ms,received_ms,latency_ms,ok`. Check: a dry run where a stand-in monitor (`bell.py` run by hand) and `ack.py` run by hand gives one row in `results/dry-run.csv`
- [ ] 1.2 Write the spike plugin in `spikes/monitor-wake/plugin/`: `.claude-plugin/plugin.json`, `monitors/monitors.json` with one monitor (`when: "always"`) running `bell.py`, which logs the named environment keys of the Global Constraints with its pid and parent pid to `monitor-env.log`, then follows its session's doorbell and prints `monitor-wake ring <n>` per ring; `hooks/hooks.json` with SessionStart, UserPromptSubmit and Stop hooks that log time, event and session id to `hooks.log`. Write a one-plugin marketplace in `spikes/monitor-wake/marketplace/`. Check: `claude plugin validate` passes on both
- [ ] 1.3 Set up the scratch folder outside the repo: `CLAUDE.md` telling the test agent to run `python3 <harness>/ack.py <n>` for each `monitor-wake ring <n>` line and then end its turn, and `.claude/settings.local.json` allowing that command. Save `claude plugin list` to `spikes/monitor-wake/results/plugin-list-before.txt`, then add the marketplace and install the spike plugin at local scope in the scratch folder. Check: `claude plugin list` run in the scratch folder shows the spike plugin at local scope, and run in the repo doesn't show it

## 2. Monitor in the Code Tab

Review tier: T1.

- [ ] 2.1 Open a new Code-tab session in the scratch folder (cheapest model, bypass mode) with computer use. Check: `monitor-env.log` has a line whose `CLAUDE_CODE_SESSION_ID` equals the SessionStart line's id in `hooks.log`, written with no agent action; record the other keys and the Claude Code version in `results/notes.md` (Code Tab)
- [ ] 2.2 Run `rounds.py --n 20` in bypass mode to `results/code-tab-bypass.csv`. Check: the CSV has 20 rows; record how many are `ok` under 5 s and the latency range in `notes.md`
- [ ] 2.3 Switch the session to default permission mode and run `rounds.py --n 5` to `results/code-tab-default.csv`. Check: the CSV has 5 rows; record the outcome in `notes.md`
- [ ] 2.4 Record what the agent receives (the notification's text, from the session's transcript) and what the Code tab shows the owner, in `notes.md` (What Is Seen). Check: both are described, with the transcript line quoted
- [ ] 2.5 Close the session, then resume it in the Code tab. Check: a new `monitor-env.log` line for the same session id appears with no agent action, and 3 rounds to `results/code-tab-resumed.csv` all wake

## 3. Monitor Lifecycle

Review tier: T1.

- [ ] 3.1 `/clear` in the Code-tab session, then ring the new id and the old id. Check: `notes.md` (Lifecycle) records whether the monitor restarted (pids in `monitor-env.log`), which id it follows, and which ring woke the session
- [ ] 3.2 Ring during a running turn (the test agent runs `sleep 20` on request), and ring 3 times within 500 ms while idle. Check: `results/lifecycle-turns.csv` counts the turns each caused, from `hooks.log`
- [ ] 3.3 Make the monitor exit (a ring line `exit` ends `bell.py` with code 0), wait 30 s, ring again. Check: `notes.md` records whether Claude Code restarted it, told the agent, or neither
- [ ] 3.4 Open a second Code-tab session in the scratch folder and have the first start a subagent. Check: `ps` shows one `bell.py` per open session and none per subagent; a ring for one session wakes only that one
- [ ] 3.5 Close both sessions. Check: no `bell.py` process is left 10 s later (`ps`, logged to `notes.md`); then `claude -p --resume <id> "say ok"` in the scratch folder starts no monitor (no new `monitor-env.log` line, no `bell.py` in `ps`)
- [ ] 3.6 Per D6, leave a Code-tab session idle at least 60 minutes, then ring once. Check: `results/lifecycle-idle.csv` has the row; `notes.md` records it

## 4. Monitor in the Terminal

Review tier: T1.

- [ ] 4.1 In an interactive `claude` in the scratch folder: check the monitor started (`monitor-env.log`), run `rounds.py --n 5` to `results/terminal.csv`, `/clear` and ring the new id, then quit. Check: the CSV has 5 rows; `notes.md` (Terminal) records the start, the `/clear` result, and that no `bell.py` is left 10 s after quitting

## 5. Async Rewake Fallback

Review tier: T1. Runs only per D2.

- [ ] 5.1 If groups 2 to 4 show the monitor meets every hard criterion, write "Not run: the monitor met the bar" in `notes.md` (Async Rewake) and tick 5.2 and 5.3 with that note. Otherwise go on. Check: the line or the runs below
- [ ] 5.2 Replace the monitor with a Stop hook (`async`, `asyncRewake`, a long `timeout`) running `rewake.py`, which waits on the doorbell and exits 2 with `monitor-wake ring <n>` on stderr; reload the plugin. Run 20 rounds in bypass mode and 5 in default mode in the Code tab, and 5 in the terminal, to `results/rewake-*.csv`. Check: row counts and outcomes in `notes.md`
- [ ] 5.3 For the hook: count `rewake.py` processes after 5 turns (pile-up), the longest wait before Claude Code ends it, and whether one is left after close or starts under `claude -p --resume`. Check: recorded in `notes.md`

## 6. Decide and Record

Review tier: T1.

- [ ] 6.1 Publish an `options` page (`spike-monitor-wake-decision`) with the results against each hard criterion, a recommendation, and the choices: the monitor, the `asyncRewake` hook (if run), or keep the background `wait`. Check: a person-made answer on the current version
- [ ] 6.2 Write `docs/decisions/0002-wake-without-an-agent-wait.md`: status and date, the results tables per mechanism and place (from `results/`), the soft-criteria findings, the inbox socket and channels left out with why (D3), and the owner's pick; add it to the Decision Records table in `docs/decisions/README.md`. Check: every hard criterion has a row per mechanism and place tried, and `sh scripts/docs/check-links.sh` passes
- [ ] 6.3 Clean up: uninstall the spike plugin and remove its marketplace, delete the scratch folder, and delete `spikes/monitor-wake/` in the same commit as the decision record. Check: `claude plugin list` matches `plugin-list-before.txt` (compared before the folder is deleted), and `git show --stat` of that commit shows `spikes/monitor-wake/` removed
- [ ] 6.4 Update `docs/roadmap.md`: this change's row moves to Done, linking the archive folder and decision 0002; if the owner picked a new mechanism, add a "Wake without an agent-run wait" row (not yet proposed) that names it and notes it covers part of item 4; update the summary. Check: `sh scripts/docs/check-links.sh` passes
- [ ] 6.5 Archive: `openspec archive spike-monitor-wake --yes --skip-specs`. Check: `openspec validate --all --strict` passes

## Acceptance

- `openspec validate --all --strict`
- `sh scripts/docs/check-links.sh`
- `git diff --stat origin/main...HEAD` touches only `docs/`, `openspec/` and (in earlier commits) `spikes/monitor-wake/`
- `claude plugin list` matches the state saved in 1.3
