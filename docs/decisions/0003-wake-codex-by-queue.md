# 0003: Waking an Idle Codex Session

Status: Decided 12/31/2026 (owner's pick)
Date: 12/31/2026
Change: [`openspec/changes/archive/2027-01-02-add-codex-answers-and-waking/`](../../openspec/changes/archive/2027-01-02-add-codex-answers-and-waking/design.md)

While a Codex session works, agent-office's hooks hand it the owner's answers, as they do in Claude Code. When the session is idle, the Office Service wakes it: it runs `codex queue` once with a short fixed message, which starts a turn, and the hooks deliver in that turn. Each wake costs the owner one short Codex turn.

Claude Code is woken another way, by a background wait ([0001](0001-wake-idle-session.md)). That can't work in Codex, where a background command that ends starts no turn.

## What Was Tested

On the owner's Mac on 12/31/2026, with `codex-cli 0.180.0` and the desktop app's engine `0.180.0-alpha.5.1`. The tests and the sources for what follows are in the change's [design](../../openspec/changes/archive/2027-01-02-add-codex-answers-and-waking/design.md#context).

| Question | Result |
|---|---|
| Can hooks deliver answers during a turn? | Yes, at a prompt, after a tool call and at a turn's stop, with the output our hooks already write |
| Does a background command that ends wake a session? | No |
| Does `codex queue --thread <id> --message <text>` wake an idle one? | Yes: in 10 s in the CLI, 7.7 s in the desktop app's engine, and 3 s and 7 s in the app's window |
| What if a turn is running? | The message runs as a turn of its own afterwards |
| What if the owner interrupted the last turn? | The message is held until the next turn |
| What if the session is closed? | The message stays queued, and the command still exits 0. With two queued, `codex exec resume` lost one |
| Can a queued message be taken back? | No |
| How can we tell that a session is open? | Codex holds a lock on a file while it is. That isn't documented |
| When does a session close? | When the owner quits, and 60 s after nobody views it. In the app's window one chat stayed open for over an hour, so how often that happens there isn't known |
| Do hooks run as soon as a plugin is added? | No. The owner has to trust them once, and any change to the plugin cancels that trust |

Not tested yet: the whole path in the desktop app with the released plugins. The change's task 8.3 does that with the owner.

## Decision

The numbers are the decisions in the change's design, which has the full reasons.

- **Hooks deliver and `codex queue` wakes** (D1). Hooks alone would leave an idle session's answer lying until the owner types. A client of Codex's app server could also start turns, but that interface is experimental and can't reach the sessions the desktop app has open.
- **The hooks carry the answers** (D21). The other design only rings a bell, and the agent always fetches. That is one path instead of two, but it costs a step for every batch, and delivery through hooks was seen to work with a real model.
- **An answer gets at most one wake** (D7, D8), and one more each time another session takes its page over. Every wake marks the answers it covers, before its command starts. If the agent leaves an answer lying, nothing wakes it again for that answer: the page says so instead. Two rare cases can cost more turns: a wake that crosses a delivery, and an error that hides a message which was sent after all. That one can cost three turns, or more if the service restarts in between.
- **Nothing is sent into a doubt** (D9, D10, D16). A session that is closed, interrupted, or can't be judged isn't woken. One with a held answer is looked at again every 30 s. That runs no program and uses no model.
- **What a session reports never chooses what runs** (D10). The service runs the first `codex` in `~/.local/bin`, `/opt/homebrew/bin` or `/usr/local/bin`, with a fixed `PATH` and without `CODEX_HOME`. It wakes no session whose records folder isn't exactly `~/.codex`. At first it used the `PATH` and the folder that the session's hooks had reported. The branch's review showed the hole in that: in the sandbox setting we recommend, an agent's command can send a report for any session, so it could have the service run a program of its own outside the sandbox. A folder is as good as a program here, because Codex's settings can name one to run.
- **A closed session isn't reopened** (D22). A reopened Codex session would have the owner's full access with nobody watching, so the two keys of [rule 8](../architecture/concepts.md#rules-that-hold-everywhere) stay. The cost is that an answer to a closed chat waits until the owner opens it.
- **The page tells the truth about it** (D14, D20). Each agent host answers for its own sessions whether an answer would reach them now. An open Codex session reads "Idle". One that is closed, interrupted, never heard from, run with another `CODEX_HOME`, or has had an answer waiting for 2 minutes reads "Idle, not listening".
- **One wake loop for every such host** (D19). Nothing in it names Codex. The host gives the command and says whether a session is open.
- **No MCP server at the center, and the service doesn't run the agents** (D23). Codex documents no MCP message that starts a turn. Running the agents ourselves would take the owner out of the windows they work in.

## What It Costs

- **Codex usage.** One short turn per wake, normally one wake for one or more answers. Three answers given in a row cause one wake if the later ones are there before the turn begins.
- **Time.** Up to 10 s in the tests for Codex to start the turn, and up to 3 s before that when the last turn has only just ended.
- **Waking for some setups.** A `codex` installed elsewhere, as nvm does, isn't found, and a session with its own `CODEX_HOME` isn't woken. Their answers arrive during a turn and with the owner's next message, and the page says "not listening": at once for the folder, and after an answer has waited two minutes for the missing `codex`.
- **Two things nobody promises us:** the lock file, which isn't documented, and `codex queue`, which is young. If either changes, wakes stop, and pages say "not listening" rather than promise a delivery.

## What Would Reopen This

- **OpenAI drops or changes `codex queue`.** The app server is then the next thing to try.
- **A background command's end, or an MCP message, starts a turn** in the CLI and the desktop app. Either could replace the queue.
- **People turn up who install `codex` elsewhere or use their own `CODEX_HOME`, and want wakes.** Then the owner approves the program and the folder once, in a dialog of the service's own, which an agent can't answer through the socket. Until then a dialog is a screen and a setting for nobody we know of.
- **Codex runs queued messages after an interruption.** Then the check for an interrupted turn goes.
- **Chats in the desktop app turn out to close most of the time.** Then reopening a closed Codex session moves up the [roadmap](../roadmap.md#codex-as-a-second-agent-host-owner-12312026). The two keys don't go.
- **Wakes cost the owner more than they're worth.** There is no switch today (D13). A closed chat is never woken, so closing one stops them for it. Removing the hooks plugin stops them only for sessions never heard. The connect switch of the roadmap's next step is what will turn them off for Codex as a whole.
