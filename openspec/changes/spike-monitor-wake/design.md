# Design: Spike Monitor Wake

## Context

See `proposal.md` for why. Today's wake, from [decision 0001](../../../docs/decisions/0001-wake-idle-session.md) and the [Claude Code binding](../../../docs/architecture/bindings/agent-host/claude-code.md): the agent runs `agent-office wait` as a background Bash task; it exits with `{"held": n}` when its session has held answers, and Claude Code wakes the agent when a background task ends. `wait` never claims, so it can't race the hooks.

What the Claude Code docs say today (checked 12/21/2026 against Claude Code 2.1.353):

- **Plugin monitors.** Declared in `monitors/monitors.json` (or `experimental.monitors` in `plugin.json`) with `name`, `command`, `description` and an optional `when`. With `when: "always"` (the default) a monitor starts at session start and on plugin reload, runs for the whole session, and what it prints reaches the agent as notifications. Monitors don't start with `-p`. Not documented: whether a line starts a turn in an idle session, whether monitors run in the Code tab, what happens after `/clear` or when the monitor exits.
- **`asyncRewake` hooks.** A command hook that "runs in the background and wakes Claude on exit code 2", with its stderr shown to the agent. Not documented: which events accept it, its time limit, and whether it starts a turn in an idle interactive session.
- **Known issues** (Claude Code's public tracker, read 12/21/2026; reports, not promises):
  - [#116697](https://github.com/anthropics/claude-code/issues/116697), open: plugin monitors never start in sessions driven over stream-json, the Agent SDK's protocol; only the interactive terminal starts them. [#117017](https://github.com/anthropics/claude-code/issues/117017) and [#110364](https://github.com/anthropics/claude-code/issues/110364) suggest the desktop app drives its Code-tab sessions that way, so monitors may never run in the Code tab.
  - [#111820](https://github.com/anthropics/claude-code/issues/111820), a comment: a tool author reports a plugin monitor waking an idle interactive session.
  - [#111286](https://github.com/anthropics/claude-code/issues/111286): a monitor that exited wasn't restarted by `/reload-plugins`; the Claude Code team says it's fixed as of 2.1.347 (the issue is still open).
  - [#66219](https://github.com/anthropics/claude-code/issues/66219), closed as stale (2.1.168): one monitor line was re-delivered as a new notification on every turn.
  - [#102635](https://github.com/anthropics/claude-code/issues/102635): long-running `asyncRewake` hooks hang new Code-tab sessions, on Windows and macOS; one comment reports it on macOS in sessions started with `start_session`, as this spike starts them, and another reports a Stop-event `asyncRewake` hook hanging the turn. [#117017](https://github.com/anthropics/claude-code/issues/117017): `asyncRewake` wakes stay queued in desktop sessions opened by a resume link until someone types. [#89960](https://github.com/anthropics/claude-code/issues/89960): `asyncRewake` sometimes blocks instead of running in the background.
- **Cross-session inbox socket and channels.** Left out of this spike (D3): the inbox isn't documented for outside processes and holds messages in bypass permission mode, which the Code tab can't approve; channels need a launch flag and failed in the Code tab in M0.

## Goals / Non-Goals

**Goals:**

- Find out whether a plugin monitor, or failing that an `asyncRewake` hook, wakes an idle open session reliably in the Code tab and the terminal, with no action from the agent.
- Record how the mechanism lives with the session, so the follow-up change can be designed without guessing.
- Give the owner the evidence to pick a mechanism, recorded as decision 0002.

**Non-Goals:**

- Shipping product code. Nothing under `crates/`, `web/`, `macos/` or `plugin/` changes.
- Designing the follow-up (`wait --follow`, the plugin manifest, skill and hook changes). It is planned from decision 0002.
- Roadmap item 4's restart check (restarting the desktop app ends the session driving the spike).

## Global Constraints

- **Versions:** Claude Code 2.1.353 at planning. The spike records the Claude Code version the app's Code tab runs and the terminal's version at the time of each run.
- **Latency:** two numbers per round, both from the moment the harness writes a ring: `turn_ms`, to the first hook line of the woken turn (UserPromptSubmit, PreToolUse or Stop, whichever comes first), and `ack_ms`, to the agent's acknowledgement. A round starts only when the session has been idle 3 s since its last Stop, as in M0.
- **Round outcomes:** `woke+acked`, `woke-no-ack` (a turn started but the model didn't run `ack.py`) or `no-wake`. The bar is judged on the wake (`turn_ms`), so a model slip isn't counted against the mechanism. As in 0001, a failed set may be run once more in full, and both sets are recorded.
- **Close:** a session is closed by the app's stop action (the session tools' stop, else the app's own Stop), and the proof is that the process named in that session's record under `<records folder>/sessions/` has exited. If it hasn't exited 10 s after stop, the session is archived instead, and the record says which action ended it. Switching away is recorded as a soft result only.
- **Permission mode:** recorded at the start of every set, from the session tools or a screenshot. A set runs only in the mode it is labelled with; when the session is in another mode, the owner is asked to switch it.
- **Early stop:** if no `bell.py` process appears within 30 s of a Code-tab session's first Stop line in `hooks.log` (desktop sessions can sit uninitialised until their first message, #117017), nor after `/reload-plugins`, the monitor fails hard criterion 2 in the Code tab. The spike records that, skips 2.2 to 3.6 except the reopen-runner resume in 3.5 (which 4.1 covers), runs group 4 in the terminal, and runs group 5 per D2. In the decision record, skipped cells read "Not run: early stop".
- **A monitor without the session id:** if `CLAUDE_CODE_SESSION_ID` isn't set for monitors, `bell.py` follows `state/doorbells/any.txt` and the harness takes `--session any`, with one test session open at a time; this is recorded as a finding for the follow-up.
- **Where state lives:** one state folder, `spikes/monitor-wake/state/`, ignored by git. A plugin installed from a marketplace runs from Claude Code's plugin cache, so its scripts read the state folder's path from `state_path.txt`, written into the plugin folder before install and also ignored by git. A plugin edit takes effect only after `claude plugin marketplace update` and `claude plugin update`, then a plugin reload or a new session.
- **Ring and ack protocol:** a ring line is `ring <run>-<n> <sent_ms>` in `state/doorbells/<session>.txt`; the agent acks with `ack.py <run>-<n>`, which logs `<session> <run>-<n> <received_ms>` to `state/acks.txt`, taking the session from `CLAUDE_CODE_SESSION_ID`. `rounds.py` matches on session, run and number, so leftovers from an earlier run never count.
- **No real pages.** The harness never publishes agent-office pages or answers, so nothing notifies the owner. The only page is the decision page in group 6.
- **Logs hold no secrets.** The monitor logs only named environment keys (`CLAUDE_CODE_SESSION_ID`, `CLAUDE_CODE_SESSION_ATTENDED`, whether `CLAUDE_CONFIG_DIR` and `CLAUDE_PLUGIN_ROOT` are set, whether `PATH` holds `agent-office`), its pid and its parent pid, never the whole environment and never a path.
- **No absolute local paths or full session ids in git.** Raw logs stay in the ignored `state/` folder. Committed results (`results/*.csv`, `results/notes.md`) show session ids by their first 8 characters and the home folder as `~`. The scratch folder is named only as "a scratch folder outside the repo". `git log -p origin/main..HEAD | grep -cE '/Users/[A-Za-z0-9._-]+/'` prints 0 (a home-folder path; the plan's own mention of the check doesn't match).

## Decisions

All six are proposed here and confirmed by the owner at plan approval; the picks and dates are filled in then.

### D1: A Throwaway Harness, Not the Real Service

The monitor watches a doorbell file the harness writes, not the agent-office service. **Recommended**, because it measures the wake alone, can't touch the owner's pages or notify, and needs no product code. The cost: the spike doesn't exercise a real `wait --follow`; that is the follow-up's first test. Alternative: run the real service with closed test pages and a shell loop around `agent-office wait`, which tests more of the path but adds pages, service load and a second variable to every failure.

### D2: Test `asyncRewake` Only If the Monitor Misses the Bar

**Recommended**, because each wake round is a model turn and the monitor is the better fit (it lives for the session; an async hook is tied to one event and may pile up one per Stop). Group 5 runs only if groups 2 to 4 show the monitor failing a hard criterion; otherwise the record says "not run" and why. Alternative: test both every time, for a full comparison table like 0001's, at about twice the turns.

### D3: Leave Out the Inbox Socket and Channels

**Recommended.** The record states why, from the docs and M0. Alternative: a five-round probe of the inbox socket in default permission mode, to learn whether it is worth revisiting if Claude Code later documents it.

### D4: The Bar

Hard criteria, all required for a mechanism to qualify:

1. **Wake:** 20 in a row with `turn_ms` under 5 s in a Code-tab session in default permission mode, 5 in a row in bypass permission mode (the owner's usual mode; the owner switches the test session to it, since the driving agent doesn't change permission modes), and 5 in a row in the terminal.
2. **Unaided start:** it starts with no action from the agent, in a new session and in a resumed one.
3. **Ends with the session:** no process of it is left 10 s after the session closes (as Close defines it).
4. **Stays out of unattended runs:** it doesn't start under a resume with the reopen runner's own flags (`claude --resume <id> --print --permission-mode dontAsk --allowedTools "Bash(agent-office:*)"`, from [resume.rs](../../../crates/agent-office/src/host/claude_code/resume.rs)).

Soft criteria, recorded as design inputs for the follow-up, not pass or fail: what it does after `/clear`, when its own process exits, with a burst of rings, with a ring during a running turn, with a subagent and with two sessions open; what the agent and the owner see; and a wake after an hour idle.

**Recommended**, because the hard criteria are exactly what would let the skill's wait rule, the SessionStart advice and the Stop nudge go, and the soft ones are what the follow-up must design around. The owner then picks among the mechanisms that qualify, or keeps the background `wait`.

### D5: Test Sessions

Test sessions run in a scratch folder outside the repo, on the cheapest model the Code tab offers (the wake is Claude Code's behaviour, not the model's), with the spike plugin installed at **local scope** for that folder only. The agent driving the spike starts, stops and archives the Code-tab test sessions with the app's session tools, falling back to computer use; the terminal session runs in a detached `tmux` session driven with `send-keys`. The owner's only steps are switching one test session to bypass mode (D4) and anything D6 adds. `claude plugin list` and `claude plugin marketplace list` are saved before the install and compared by name and scope after the clean-up (versions may move, since agent-office updates itself). Clean-up archives the test sessions and removes their transcripts folder under `<records folder>/projects/`. **Recommended**, because it keeps the spike out of every other session and costs the least usage. Approving the plan approves this install and its removal. If local scope doesn't load in the Code tab, the spike stops and asks before using user scope.

### D6: Long Idle

One wake after at least 60 minutes idle in the Code tab. **Recommended**: a monitor must hold across long quiet spells, and this costs one turn and no owner time. It doesn't close the sleep check in [Known Gaps](../../../docs/architecture/README.md#known-gaps), which is about an hour-long Mac sleep. Alternatives: also a wake across a Mac sleep of an hour or more (the owner puts the Mac to sleep and wakes it), which would close that gap for the monitor; or no long-idle check.

## Spike Steps

| Step | What It Does | What It Records |
|---|---|---|
| Harness (group 1) | `ring.py` writes rings, `ack.py` logs acks and `rounds.py` runs rounds, all on the protocol in Global Constraints. The spike plugin's monitor `bell.py` follows its session's doorbell and prints each ring; SessionStart, UserPromptSubmit, PreToolUse and Stop hooks log times and ids. | `turn_ms`, `ack_ms` and an outcome for every round |
| Code tab (group 2) | Opens a session, checks the monitor started, runs the wake rounds | Hard criteria 1 and 2 in the Code tab, the environment the monitor sees, what the agent and the owner see |
| Lifecycle (group 3) | `/clear`, mid-turn and burst rings, the monitor's own exit, two sessions and a subagent, close, a resume with the reopen runner's flags, an hour idle | Hard criteria 3 and 4, and the soft criteria |
| Terminal (group 4) | The same in an interactive `claude` in the scratch folder | Hard criteria 1 to 4 in the terminal |
| Fallback (group 5) | Per D2, an `async` + `asyncRewake` Stop hook running a doorbell wait that exits 2 on a ring | The same table for the hook, plus whether hooks pile up one per Stop and its time limit |
| Decide (group 6) | An options page with the results; the owner picks; decision 0002 | The pick, the record, the clean-up |

## Interfaces

| Group | Consumes | Produces |
|---|---|---|
| 1 Harness | Nothing | `spikes/monitor-wake/harness/` (`ring.py`, `ack.py`, `rounds.py`), `spikes/monitor-wake/plugin/` (manifest, `monitors/monitors.json`, `hooks/hooks.json`, `bell.py`, `log_hook.py`, ignored `state_path.txt`), `spikes/monitor-wake/marketplace/`, `spikes/monitor-wake/.gitignore` (`state/`, `plugin/state_path.txt`), the ignored `state/` folder (`doorbells/`, `acks.txt`, `hooks.log`, `monitor-env.log`), the scratch folder's `CLAUDE.md` and `.claude/settings.local.json`, `results/plugin-list-before.txt` and `results/marketplace-list-before.txt` |
| 2 Code tab | Group 1 | `results/code-tab-*.csv`, `results/notes.md` sections Code Tab and What Is Seen |
| 3 Lifecycle | Groups 1 and 2 | `results/notes.md` section Lifecycle, `results/lifecycle-*.csv` |
| 4 Terminal | Group 1 | `results/terminal.csv`, `results/notes.md` section Terminal |
| 5 Fallback | Group 1 | `results/rewake-*.csv`, `results/notes.md` section Async Rewake, or a "not run" line |
| 6 Decide | Groups 2 to 5 | `docs/decisions/0002-wake-without-an-agent-wait.md`, `docs/decisions/README.md`, `docs/roadmap.md`; removes `spikes/monitor-wake/`, the spike plugin and the scratch folder |

## Review Focus

- The decision record reports what was seen, with the CSV numbers, not what the docs promise.
- Every hard criterion has a result for each mechanism and place tried, or a stated reason it wasn't tried.
- No product file changed; the spike folder is gone at the decision commit; the plugin and marketplace lists match their state before by name and scope.
- No absolute local paths or full session ids anywhere in the branch's history, and no environment values beyond the named keys.
- Each round's outcome separates a wake failure from a model slip.

## Risks / Trade-offs

- [The Code tab may not load a local-scope plugin] → stop and ask before a user-scope install (D5).
- [The Code tab may never start plugin monitors (#116697)] → the early stop finds it in one session; the terminal result and the fallback still get tested, so the decision has evidence either way.
- [A monitor line may reach the agent only at its next turn, not start one] → that fails hard criterion 1; group 5 then runs.
- [`asyncRewake` hooks have hung desktop sessions (#102635)] → only test sessions run the fallback; 5.3 records start hangs and queued wakes, and a hung test session is stopped and archived.
- [The monitor may keep the old session id after `/clear`] → recorded as a soft criterion with the workaround seen (such as the SessionStart hook telling the monitor its new id); the follow-up designs around it.
- [Usage] → about 60 short turns on the cheapest model, more if group 5 runs.
- [Test sessions load everything at user scope too: the owner's other plugins with their hooks and monitors, and the global `CLAUDE.md`] → `plugin-list-before.txt` lists them, and `notes.md` names which load. They add turn time and usage, which is one reason the bar is judged on `turn_ms`. The agent-office plugin's hooks also register each test session, and those `sessions` rows are never pruned ([Known Gaps](../../../docs/architecture/README.md#known-gaps)); with a handful of test sessions that is accepted and recorded.
- [The cheapest model may skip the ack] → rounds are classed `woke-no-ack`, not failures of the wake.

## Assumptions

- The background `wait` keeps working until a follow-up replaces it; this spike changes nothing the owner runs.
- The decision bar of 0001 (20 in a row under 5 s) still fits; D4 adds lifecycle criteria to it.

## Migration Plan

None. Nothing ships; the spike folder, the spike plugin and the scratch folder are removed.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 | Fresh general-purpose reviewer | 6: logs would put local paths and session ids in public history; no shared state location for a plugin run from the cache; acks couldn't tell sessions or runs apart; Close undefined; the bar counted model slips as wake failures and ignored other user-scope config; clean-up missed the marketplace, test sessions and transcripts, and the terminal step couldn't be driven | Ignored `state/` folder and `state_path.txt`; ids shortened and paths as `~` in committed results with a `/Users/` grep in Acceptance; ring and ack protocol keyed by session and run; Close defined by the session process exiting; `turn_ms` and round outcomes, one rerun allowed; default mode for the 20 rounds with the owner switching to bypass for 5; marketplace list, session archive and transcript removal in clean-up; `tmux` for the terminal; minors applied (group 5 trigger, burst tool, D6 reason, reopen runner flags, list comparison from git, decision page deleted) |
| 2 | Same reviewer, confirmation pass | 2: the `/Users/` check matched the plan's own text, so it could never pass; nothing checked the permission mode a new session starts in | Check now matches home-folder paths only; mode recorded at the start of every set, owner asked to switch when it differs; minors applied (archive as the Close fallback, reopen-runner wording in the step table and proposal, a prompt piped to the `--print` resume, an `any` doorbell when monitors lack the session id, `--count` ids, a `tmux` check) |
| 3 | Same reviewer, confirmation pass | None; 2 minors (the `any` doorbell against the two-session check, archive as both Close fallback and soft result) | Both minors applied in 2.5, 3.4 and 3.5. No further material findings |
| 4 | Owner question, then this session | The owner asked whether existing Claude Code issues had been checked; they hadn't. The tracker shows plugin monitors may never start in stream-json sessions, which may include the Code tab (#116697), and that `asyncRewake` has hung desktop sessions (#102635, #117017, #89960) | Known Issues added to Context; an Early Stop when the Code tab starts no monitor; checks for re-delivery (#66219), start hangs and queued wakes; risks updated |
| 5 | Same reviewer, review pass | 1: after an early stop, the resumed half of criterion 2 and all of criterion 4 went untested | 4.1 now resumes the terminal session and runs the reopen-runner resume; the Early Stop keeps that check; minors applied ("Not run: early stop" cells, the 30 s clock starts at the first Stop, #102635's macOS and Stop-hook reports, #111286 still open). No further material findings after the fix |
