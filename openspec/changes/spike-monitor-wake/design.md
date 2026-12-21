# Design: Spike Monitor Wake

## Context

See `proposal.md` for why. Today's wake, from [decision 0001](../../../docs/decisions/0001-wake-idle-session.md) and the [Claude Code binding](../../../docs/architecture/bindings/agent-host/claude-code.md): the agent runs `agent-office wait` as a background Bash task; it exits with `{"held": n}` when its session has held answers, and Claude Code wakes the agent when a background task ends. `wait` never claims, so it can't race the hooks.

What the Claude Code docs say today (checked 12/21/2026 against Claude Code 2.1.353):

- **Plugin monitors.** Declared in `monitors/monitors.json` (or `experimental.monitors` in `plugin.json`) with `name`, `command`, `description` and an optional `when`. With `when: "always"` (the default) a monitor starts at session start and on plugin reload, runs for the whole session, and what it prints reaches the agent as notifications. Monitors don't start with `-p`. Not documented: whether a line starts a turn in an idle session, whether monitors run in the Code tab, what happens after `/clear` or when the monitor exits.
- **`asyncRewake` hooks.** A command hook that "runs in the background and wakes Claude on exit code 2", with its stderr shown to the agent. Not documented: which events accept it, its time limit, and whether it starts a turn in an idle interactive session.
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
- **Latency:** measured from the moment the harness writes a ring to the moment the woken agent's acknowledgement is logged. A round starts only when the session has been idle 3 s since its last Stop, as in M0.
- **No real pages.** The harness never publishes agent-office pages or answers, so nothing notifies the owner. The only page is the decision page in group 6.
- **Logs hold no secrets.** The monitor logs only named environment keys (`CLAUDE_CODE_SESSION_ID`, `CLAUDE_CONFIG_DIR`, `CLAUDE_CODE_SESSION_ATTENDED`, `CLAUDE_PLUGIN_ROOT`, whether `PATH` holds `agent-office`), its pid and its parent pid, never the whole environment.
- **No absolute local paths** in the decision record, the roadmap or commits. The scratch folder is named only as "a scratch folder outside the repo".

## Decisions

All six are proposed here and confirmed by the owner at plan approval; the picks and dates are filled in then.

### D1: A Throwaway Harness, Not the Real Service

The monitor watches a doorbell file the harness writes, not the agent-office service. **Recommended**, because it measures the wake alone, can't touch the owner's pages or notify, and needs no product code. The cost: the spike doesn't exercise a real `wait --follow`; that is the follow-up's first test. Alternative: run the real service with closed test pages and a shell loop around `agent-office wait`, which tests more of the path but adds pages, service load and a second variable to every failure.

### D2: Test `asyncRewake` Only If the Monitor Misses the Bar

**Recommended**, because each wake round is a model turn and the monitor is the better fit (it lives for the session; an async hook is tied to one event and may pile up one per Stop). Group 5 runs only if group 2 or 3 fails a hard criterion; otherwise the record says "not run" and why. Alternative: test both every time, for a full comparison table like 0001's, at about twice the turns.

### D3: Leave Out the Inbox Socket and Channels

**Recommended.** The record states why, from the docs and M0. Alternative: a five-round probe of the inbox socket in default permission mode, to learn whether it is worth revisiting if Claude Code later documents it.

### D4: The Bar

Hard criteria, all required for a mechanism to qualify:

1. **Wake:** 20 in a row under 5 s in a Code-tab session in bypass permission mode (the owner's usual mode), 5 in a row in default mode, and 5 in a row in the terminal.
2. **Unaided start:** it starts with no action from the agent, in a new session and in a resumed one.
3. **Ends with the session:** no process of it is left 10 s after the session closes.
4. **Stays out of unattended runs:** it doesn't start under `claude -p --resume`.

Soft criteria, recorded as design inputs for the follow-up, not pass or fail: what it does after `/clear`, when its own process exits, with a burst of rings, with a ring during a running turn, with a subagent and with two sessions open; what the agent and the owner see; and a wake after an hour idle.

**Recommended**, because the hard criteria are exactly what would let the skill's wait rule, the SessionStart advice and the Stop nudge go, and the soft ones are what the follow-up must design around. The owner then picks among the mechanisms that qualify, or keeps the background `wait`.

### D5: Test Sessions

Test sessions run in a scratch folder outside the repo, on the cheapest model the Code tab offers (the wake is Claude Code's behaviour, not the model's), with the spike plugin installed at **local scope** for that folder only. The agent driving the spike opens and drives the Code-tab sessions itself with computer use. `claude plugin list` is saved before the install and compared after the clean-up. **Recommended**, because it keeps the spike out of every other session and costs the least usage. Approving the plan approves this install and its removal. If local scope doesn't load in the Code tab, the spike stops and asks before using user scope.

### D6: Long Idle

One wake after at least 60 minutes idle in the Code tab. **Recommended**: the M5 trial never ran its hour-long check ([Known Gaps](../../../docs/architecture/README.md#known-gaps)), and a monitor must hold across long quiet spells. Alternatives: also a wake across a Mac sleep (the owner puts the Mac to sleep and wakes it), or no long-idle check.

## Spike Steps

| Step | What It Does | What It Records |
|---|---|---|
| Harness (group 1) | `ring.py` appends `ring <n> <sent_ms>` to the session's doorbell file; `ack.py <n>` logs the receive time; `rounds.py` gates on idle, rings, waits up to 10 s for the ack and writes a CSV. The spike plugin's monitor `bell.py` follows its session's doorbell and prints each ring; SessionStart, UserPromptSubmit and Stop hooks log times and ids. | A measurable send and receive time for every round |
| Code tab (group 2) | Opens a session, checks the monitor started, runs the wake rounds | Hard criteria 1 and 2 in the Code tab, the environment the monitor sees, what the agent and the owner see |
| Lifecycle (group 3) | `/clear`, mid-turn and burst rings, the monitor's own exit, two sessions and a subagent, close, `claude -p --resume`, an hour idle | Hard criteria 3 and 4, and the soft criteria |
| Terminal (group 4) | The same in an interactive `claude` in the scratch folder | Hard criteria 1 to 4 in the terminal |
| Fallback (group 5) | Per D2, an `async` + `asyncRewake` Stop hook running a doorbell wait that exits 2 on a ring | The same table for the hook, plus whether hooks pile up one per Stop and its time limit |
| Decide (group 6) | An options page with the results; the owner picks; decision 0002 | The pick, the record, the clean-up |

## Interfaces

| Group | Consumes | Produces |
|---|---|---|
| 1 Harness | Nothing | `spikes/monitor-wake/harness/` (`ring.py`, `ack.py`, `rounds.py`), `spikes/monitor-wake/plugin/` (manifest, `monitors/monitors.json`, `hooks/hooks.json`, `bell.py`), `spikes/monitor-wake/marketplace/`, the scratch folder's `CLAUDE.md` and `.claude/settings.local.json`, `spikes/monitor-wake/results/plugin-list-before.txt` |
| 2 Code tab | Group 1 | `results/code-tab-*.csv`, `results/notes.md` sections Code Tab and What Is Seen |
| 3 Lifecycle | Groups 1 and 2 | `results/notes.md` section Lifecycle, `results/lifecycle-*.csv` |
| 4 Terminal | Group 1 | `results/terminal.csv`, `results/notes.md` section Terminal |
| 5 Fallback | Group 1 | `results/rewake-*.csv`, `results/notes.md` section Async Rewake, or a "not run" line |
| 6 Decide | Groups 2 to 5 | `docs/decisions/0002-wake-without-an-agent-wait.md`, `docs/decisions/README.md`, `docs/roadmap.md`; removes `spikes/monitor-wake/`, the spike plugin and the scratch folder |

## Review Focus

- The decision record reports what was seen, with the CSV numbers, not what the docs promise.
- Every hard criterion has a result for each mechanism and place tried, or a stated reason it wasn't tried.
- No product file changed; the spike folder is gone at the decision commit; `claude plugin list` matches its state before.
- No absolute local paths and no environment values beyond the named keys.

## Risks / Trade-offs

- [The Code tab may not load a local-scope plugin] → stop and ask before a user-scope install (D5).
- [A monitor line may reach the agent only at its next turn, not start one] → that fails hard criterion 1; group 5 then runs.
- [The monitor may keep the old session id after `/clear`] → recorded as a soft criterion with the workaround seen (such as the SessionStart hook telling the monitor its new id); the follow-up designs around it.
- [Usage] → about 60 short turns on the cheapest model, more if group 5 runs.
- [The owner's real agent-office plugin also runs in test sessions] → harmless: test sessions own no pages, so its hooks only register them. Recorded so its log lines aren't mistaken for the spike's.

## Assumptions

- The background `wait` keeps working until a follow-up replaces it; this spike changes nothing the owner runs.
- The decision bar of 0001 (20 in a row under 5 s) still fits; D4 adds lifecycle criteria to it.

## Migration Plan

None. Nothing ships; the spike folder, the spike plugin and the scratch folder are removed.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
