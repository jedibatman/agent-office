# Design: Add Codex Answers and Waking

Hooks deliver answers to a Codex session while it works, as they do in Claude Code. When a session is idle, the service wakes it: it runs a command of the host's once, in Codex `codex queue` with a fixed message. That starts a turn, and the hooks deliver in it. Waking is one idea with two ways: by the service, as here, or by a command the agent keeps running, as in Claude Code. An implementer needs only this folder, `serve-several-agent-hosts`, the repo and `AGENTS.md`.

## Context

Facts from the spike of 12/31/2026, with `codex-cli 0.180.0` and the desktop app's engine `0.180.0-alpha.5.1`. **Tested** was run on the owner's Mac. **Documented** is in Codex's docs. **Source** was read in Codex's code at tag `rust-v0.180.0`.

| Fact | Basis |
|---|---|
| SessionStart, UserPromptSubmit, PostToolUse and Stop fire, and accept the output our hook already writes | Tested |
| In a main chat, a fork and a fork of a fork, `CODEX_SESSION_ID`, `CODEX_THREAD_ID` and the hooks' `session_id` are all the chat's own id. They stay the same after a resume and after compaction | Tested |
| In a helper agent, `CODEX_THREAD_ID` is the helper's own, while `CODEX_SESSION_ID` and the hooks' `session_id` are the parent's, and the hooks carry an `agent_id` | Tested |
| Codex's app server page says a fork keeps the original's session id. The variables and hooks of 0.180.0 don't | Documented; tested otherwise |
| A chat on a shared Codex server that was started from a Claude Code session sees that session's `CLAUDE_CODE_SESSION_ID` | Tested on a server started by hand |
| Hooks run in a login shell, outside the sandbox | Source; tested |
| Started with the other app's id variable already in its environment, as it would be inside that app, each app's hooks get their own real id on stdin and see the other app's variable. Neither app was run inside the other for real. Claude Code: SessionStart and UserPromptSubmit. Codex: SessionStart, UserPromptSubmit, PostToolUse and Stop | Tested, fake model |
| In a Codex hook, `CODEX_SESSION_ID` is not the hook's own id. It is whatever the app inherited, or unset. A command the model runs has the right one. Claude Code overwrites an inherited `CLAUDE_CODE_SESSION_ID` with the real one | Tested, fake model |
| A background command that exits starts no turn | Tested |
| `codex queue --thread <id> --message <text>` starts a turn in an idle session: 10 s in the CLI, 7.7 s in the desktop engine, 3 s and 7 s in the desktop window with the owner watching | Tested |
| Sent during a turn, the message runs as its own turn afterwards | Tested |
| After the owner interrupts a turn, it is held until the next turn | Tested |
| Sent to a closed session, it stays queued. Two of them, and `codex exec resume` lost one | Tested |
| A queued message can't be taken back | Tested |
| Codex holds a file lock on `<CODEX_HOME>/thread-writer-locks/<id>.lock` while the session is open, and removes the file when it closes | Tested; source. Not documented |
| A session nobody is viewing closes after 60 s | Tested on the engines. In the desktop window, one real chat stayed open for over an hour, but whether the owner had switched chats isn't known |
| The owner must trust a plugin's hooks once. `codex exec` skips untrusted hooks and says nothing | Tested |
| Trust covers every file in the plugin, so any change to one cancels it | Tested; source |
| With the hooks in one plugin and the skill in another, updating the skill keeps the hooks trusted | Tested |
| `Interrupt` fires within about 0.2 s of the owner interrupting, and Stop then doesn't. It needs the same trust | Tested |
| `Interrupt` has a timeout of 1 to 3 s, can't restart the turn, and accepts no plain text | Documented |
| `SessionEnd` fires on quit, when `codex exec` ends, on archive and delete, and on the 60 s unload. It doesn't when the terminal closes or the process is killed | Tested |
| About 40,000 characters of a command's output (10,000 tokens) reach the model by default: the first and last thirds, with the middle dropped. A model Codex doesn't know gets 10,000 bytes. The full output is in the transcript, but the model isn't told so | Tested; the 10,000 bytes from the source |
| `codex queue` returns in 32 to 62 ms. Exit 0 means only that the message is queued, also for a closed session. With the queue database locked it takes 16 s, then exits 1 | Tested |
| Additional context over about 2,500 tokens is cut to a preview. `additionalContextLimit` raises that; nothing raises it for Stop's reason | Documented |

## Goals and Non-Goals

**Goals.** A Codex session publishes, gets answers during its turn and is woken when idle. At most one wake for an answer, and one more each time its page is taken over (D8 has the rare exceptions). Claude Code unchanged. The page never says a session will get an answer that it won't.

**Non-goals.** Running `codex plugin` for the owner, a link to the session, live open and closed status, unattended reopen, sandbox setup. A setting to turn wakes off (D13).

## Decisions

- **D1 Hooks deliver and `codex queue` wakes** (owner, 12/31/2026: Design A of the spike). It beats a client of Codex's app server, which is experimental and can't reach sessions the desktop app has open, and it beats hooks alone, which leave an idle session's answer waiting until the owner types. It costs up to 10 s and one short turn per wake. Recorded as decision 0003. If OpenAI drops `codex queue`, the app server is the fallback.
- **D2 The session id is `CODEX_SESSION_ID`, then `CODEX_THREAD_ID`.** The CLI's id has to be the one the hooks send, or a page's answers never arrive. `CODEX_SESSION_ID` was that id in every case tested: main chats, forks, forks of forks and helper agents. `CODEX_THREAD_ID` was not in a helper agent, whose pages would belong to an id no hook reports. The cost is that we can't tell which helper published. Codex's app server page says a fork keeps the original's session id, which would send a fork's answers to the original chat. The installed version doesn't do that, but a later one might, so task 8.3 checks a fork once in the real app. If that ever differs, take the id from the hooks' side and look for another way to name helpers.
- **D3 With two hosts' variables, the hooks' record says which session is inside** (owner, 12/31/2026). Codex started from Claude Code sees both apps' session ids, and so does Claude Code started from Codex. A command's environment doesn't say which one is inside. A hook's does: its own app gives it the real session id on stdin, its command line names its host, and any other host's id in its environment was there before its session began. So every hook call sends that other id with its signal, if there is one, and it is kept as the session's `outer_session`. A command that finds both ids asks the service.
  - **The rule.** The service names the session that is inside when its record names the other, the other's doesn't name it back, and hooks have been heard from both. In every other case it says it can't tell. The command is then refused as a usage error that names both hosts and `--host`, and nothing is written or taken.
  - **No record.** Hooks not approved, never run, or that didn't see the variable. Both sessions must have been heard, because a silent one could be the one inside.
  - **Records that contradict each other.** They can: Claude Code session A is started from Codex session B, and later B is resumed from inside A. Each record then names the other, and commands in both see the same two ids. Nothing in our reach tells them apart, so it is refused until a later hook call clears one.
  - **Clearing.** Every hook call overwrites the record. A hook that sees no other id leaves the field out, and the service reads a signal without it as "none" and clears the record. So a session resumed from a clean terminal is cleared by its first hook, before its first command. The field is never sent as `null`: a service from before this change refuses fields it doesn't know, and that would break every Claude Code hook between an app swap and the restart. Left out, an ordinary Claude Code signal is byte for byte today's. Every hook comes from the same app as the service, so a missing field can be trusted; the one exception is a hook already running while the app is swapped, and the session's next hook corrects it. Helper agents' hooks count too: they come from the same program, and leaving them out would need a third state, "not said". A helper's commands carry the parent's id, so they get the parent's answer.
  - **An id, not a yes or no.** In a chain of three, Claude Code A, Codex B, Claude Code C, the command in C sees B and C. C's record names B and B's names A, so the answer is C.
  - **A leftover variable gets the right answer too.** A shared Codex server first started from a Claude Code session passes that session's id to every chat opened later (tested). The chat's hooks see it, so the chat is the one inside.
  - **What can still go wrong.** One case. A was started from B, both were heard, B is then resumed inside A, and B's record doesn't show it. B's commands are then filed under A. The record can be out of date because B's hooks no longer run (their approval was lost, or they are turned off), because a hook call failed or timed out, or because a late hook from another open copy of B overwrote it. The next hook call of B that gets through repairs it. Until then the page lands with the session that started B, not with a stranger, and `--host codex` avoids it.
  - **Where it applies.** `publish`, `take`, `answers`, `reply`, `thread`, `delete` and `wait`. `--host` overrides it without asking, and so does a `--session` that equals one of the two ids. A `--session` that equals neither works as it does today. `answer`, `state`, `asset`, `open` and `show` take no session. `quiet-sessions` leaves out both ids, since listing its own session is the worse mistake. Our own fixed texts (the wake message, the "more answers" line) keep `--host codex`: they know their host, and it saves the question.
  - **Used for nothing else.** Not for who gets an answer, wakes, labels, reopening, or anything on screen. The record can't tell a real pair from a leftover variable, so it mustn't grow into "these two belong together" (roadmap, Codex step 8).
  - **Cost.** One column, one short request when both ids are present, and a Claude Code command started inside Codex now needs the service to have heard its hooks. Refusing every time was the first plan. It asked the agent for a flag in every such session, for something the hooks already know. A fixed order would be silently wrong one way round. Walking up the process list depends on program names and on `ps` being allowed.
  - **Tested in both directions** on 12/31/2026, with the other app's variable set by hand (Context). Task 3.1 repeated it with one app really started inside the other, and both directions pass ([results](#one-app-inside-the-other)), so the lookup is used. Had one failed, every command that sees both ids would be refused, because a direction we can't see could be the true one.
- **D4 Hooks never guess.** A Codex hook takes its session from stdin and nowhere else, because the variable there can be another session's (tested). The Codex plugin's commands say `--host codex`, and a hook with no `--host` is Claude Code's, as installed today. A build from before this change ignores the new form, warns and exits 0.
- **D5 The hook code is shared.** `host/hooks.rs` gets today's gate, claim, write, ack and Stop logic, and each host gives it a profile: where the session comes from, the limits, the advice lines and, since `ask-on-pages`, how questions are kept on pages. A copy for Codex would be quicker to write, but the timing rules are the subtle part, and two copies would drift.
- **D6 A helper agent's hooks keep the turn as it is.** A helper's tool call after its parent stopped would mark the parent busy, and a busy session is never woken. Claude Code's rule stays, since nothing there depends on it. A direct push to Claude Code would (D19). A helper's signal still counts as hearing from the session, which has two costs. While they come less than 3 s apart, the session never settles, so a wake waits although the page reads "Idle". And one that comes after a wake ends `wake_out` early, so a newer answer can cause a second wake before the first one's turn has begun. Each ends with the helper.
- **D7 The wake uses the stored turn, without the 30-minute rule.** A turn that reads idle only because it went quiet may still be running, in one long command. The cost: when a turn ends and no hook says so, as when the service restarts at that moment, the session isn't woken again until its next signal. The page then says so (D14).
- **D8 A mark on each answer limits the wakes, and one time per session spaces them.** `answers.woken_ms` is the time of the wake that covered the answer. An answer is due while it is held and has no mark. `begin_wake` marks every due answer of the session, and `cancel_wake` clears that wake's marks. So an answer causes at most one wake each time a session takes over its page, and an answer the agent leaves lying can't start a loop that spends turns: the page shows it as undelivered (D14). `sessions.woken_ms` only says whether a wake is still out (2 minutes) and since when an answer is stuck. Both are written before the command starts, because a missed wake costs a wait and a repeated one costs the owner's usage. Settled with it:
  - **A takeover clears the marks on the page's answers,** claimed ones too, because the new owner was never woken for them. Each is due again, for the new owner. That can't loop, since every takeover is a turn of the new owner's.
  - **A lease that ends, or a claim given back, leaves the mark as it was.** An answer with no mark, claimed while a wake went out for others, becomes due and gets its own wake. An answer with a mark has had its wake. It stays held until the session's next hook, and the page shows it as stuck.
  - **A wake covers the answers held at that moment, not the claimed ones.** A claimed one is being delivered, and the rule above catches it if that fails. An answer marked by an earlier wake keeps that mark, so cancelling this one doesn't make it due again.
  - **A crash after `begin_wake` and before the command** leaves the marks, and that batch gets no wake. This stays undetected on purpose. The gap is milliseconds, and closing it would take a second write for every wake and a guess at the next start about whether the command ran. The answers still come with the session's next hook or the next new answer's wake, and the page says "not listening" after 2 minutes. An ordinary stop is no crash: it takes such a wake back ([An Ordinary Stop](#an-ordinary-stop)).
  - **An error exit can hide a sent message.** With a local Codex daemon running, `codex queue` hands it the message over a socket. A daemon that stores the message and dies before it replies leaves an error exit, so the wake is taken back and tried again. Each such try can start a short turn with nothing new in it, so one batch can cost three turns instead of one, and a restart of the service in between starts the count again. It takes a crash in the same instant every time, and usually the first turn has taken the answers before the next try, 30 s later. Counting every error as sent would end it, but then a locked queue, the ordinary failure, would lose the wake.
  - **After the upgrade every answer has no mark.** No released version sent wakes, so an answer held then is due its first one, if its session is open and idle. Only a development database can hold a session that was already woken; it may be woken once more. A database that went back to 0.4.0 by hand can hold old marks ([Upgrade and Way Back](#upgrade-and-way-back)).
  - **The clock doesn't decide what is due.** A clock that steps, either way, can only end the "out" time early or stretch it to under 4 minutes, so a new answer's own wake comes sooner or later, never twice and never not at all. It also moves when a stuck answer shows. One exception isn't guarded: if the clock steps back and a second wake falls on the exact millisecond of an earlier one, and then fails to start, both lose their marks. That costs one extra turn.
  - **Weighed: comparing each answer's time with the last wake's,** which needs no column. It was built and dropped. It lost an answer whose claim ended after a later wake, and one taken over by a session woken since. To survive a clock that steps back it had to change answers' times, which put replies out of order and held back updates. The mark costs one column and one more write for each wake and each takeover.
- **D9 A closed session is left alone, and looked at again every 30 s while it has answers held.** That covers a desktop chat the owner clicked away from. The chat may close after a minute; when the owner comes back to it, its lock is taken again and the wake goes out within 30 s. The check is one file open, with no program run and no model use.
- **D10 "Can't tell" means no wake.** For unattended reopen the same doubt counts as open. Both choose the side that does nothing. If Codex moves its lock folder, wakes stop, the log says `no_session_records` and pages say "not listening". Answers still come with the next prompt.
  - **The same goes for what a session reports: it never chooses what runs.** A wake SHALL run the first `codex` in `~/.local/bin`, `/opt/homebrew/bin` or `/usr/local/bin`, with the service's fixed `PATH` and without `CODEX_HOME`. It SHALL ignore the reported `PATH`. A session whose records folder isn't exactly `~/.codex` SHALL NOT be woken (`other_codex_home`).
  - **Why.** The first build ran the first `codex` on the reported `PATH`, and passed a custom records folder on as `CODEX_HOME`. In the sandbox setting our docs recommend, a command can reach the service's socket and send a signal with any session, `PATH` and folder, and the service would then run that agent's program outside its sandbox. The folder is a second way in: `codex queue` reads `.env` and `config.toml` there, connects to a server's socket there, and can run the sign-in command that the config names (Codex's source). Tests over the real socket did both on that build.
  - **What "exactly" means.** The names are compared, part by part, and nothing on disk is looked at. Extra slashes and `.` parts make no difference. A `..`, or a link somewhere else that leads to `~/.codex`, makes another name, because what a link leads to can change between the check and the command. If `~/.codex` is itself a link, that is the owner's doing and Codex follows it too, so it counts. The command never gets the folder, only the absence of `CODEX_HOME`, so a mistake in the comparison could wake a session from the wrong folder but never run anything from another one.
  - **Where it is checked.** In the wake itself, since both `POST /signals` and `POST /pages` carry a folder. `unreachable_since` asks the same function, so such a session reads "Idle, not listening" and not "Idle".
  - **The cost.** A `codex` installed elsewhere, as by nvm, isn't found, and sessions with a custom `CODEX_HOME` get no wakes. Their answers still come during a turn and with the next prompt.
  - **What would reopen it:** real users of either. Then a dialog in which the owner approves the program and the folder, since an agent can't answer that through the socket. Asking now would add a dialog and a setting for nobody we know of. Checking a signature on the program instead wouldn't close the second way in.
- **D11 Two plugins, in a marketplace of their own.** The hooks plugin is frozen, so the owner trusts it once. The marketplace is `agent-office-codex`, because `agent-office` may already be registered in Codex from the stopgap. A changed hooks plugin would need a new version and the owner's trust again, so a golden test guards it. The first **stable** tag that carries it freezes it, not the merge: every merge publishes a prerelease, and until that tag it may still change. Anyone who approved a prerelease's hooks may then have to approve them again. So it holds every hook we can foresee needing, and D17 says why the rest are out. The roadmap's next step, Connect Codex, will do by one click of the owner what is done by hand here. It must read a hand-made setup as connected, so the marketplace's name, both plugins' names and the hooks plugin's files are fixed from this change on.
- **D12 One source for the skill, with each host's parts filled in when its plugin is written** (owner, 12/31/2026: the full skill first, not a Codex section on top of Claude Code's text). A section on top would have made the skill say two things in five places and left the agent to pick the right one. Now each host reads one text that is written for it.
  - **How.** `plugin/skills/agent-office/SKILL.md` stays Claude Code's whole text. Fifteen places in it get a pair of HTML comments around them, `<!-- host:<name> -->` and `<!-- /host -->`. `codex/skill-parts.md` holds Codex's text for the same fifteen names, and a sixteenth, `description`, for the description line at the top, which can't hold a comment. Claude Code's skill is the source without the comments. Codex's is the source with each part swapped. One function does both, with no library.
  - **How much is the host's.** The source is 440 lines and 61,747 bytes. 26 of those lines hold one of the words that Codex's text is searched for. Counting whole parts it is 61 lines and about 2,200 of 10,600 words. Seven tenths of that is one part: three sections in a row on waiting, reopened runs and reconnecting. Everything else, the approval rules included, is shared.
  - **What keeps one app's words from the other's agent.** Claude Code's text is made without reading Codex's file. Codex's built text is searched by a test for Claude Code's tools, variables, section names and the wait. A marker that is misspelled, left open, doubled or missing on either side is an error, and a test builds both texts, so it fails there and never on the owner's Mac.
  - **A checkout still works.** Claude Code can load `plugin/` straight from a checkout. It then gets its own complete text with a few comments in it, and nothing for Codex. The lines at the top of the file stay as they are, so it loads as before.
  - **Why not another way.** Placeholders with both hosts' texts in other files would be more even, but a checkout would then load a skill with holes in it. A neutral source with the built file checked in beside it keeps 62 KB twice, and every edit to the skill has to be made and merged twice. A templating library is a dependency for one search and replace.
  - **What it costs.** Codex's parts aren't in the file one reads, so a change inside a part has to be looked at in both. Rules both hosts share stay outside the parts, down to marking half a sentence, and Codex's file records a short hash of each of Claude Code's parts, so a test fails until someone has looked. A third host would add a file. If the parts grow past about a third of the text, split the skill into files the agent loads when it needs them.
- **D13 Waking is always on, with no switch** (owner, 12/31/2026). The owner's own answer starts them, as it wakes Claude Code today, and each answer can start only one turn. A setting needs a screen and a dialog, and the owner can already stop it for one chat: a closed chat is never woken, and an interrupted one isn't until the owner's next message. Corrected 12/31/2026: this said that removing the hooks plugin stops the wakes. That holds only for sessions never heard. One heard before can still be woken while it is open. The connect switch of the roadmap's next step is what will turn waking off for Codex. The owner was told so on 12/31/2026.
- **D14 An open Codex session reads "Idle" and a closed one "Idle, not listening".** These are the words the page has, and they are true: nothing wakes a closed one. The state is read with the page, and an answer that finds its session closed makes the page look again. A session that closes while its page is on screen shows it at the next read. So does one that opens again: reopening a chat sends nothing until its next turn, so an open page keeps "Idle, not listening" until its next read, and the guide says to reload it. Watching for either is a later step. **An open session with a stuck answer also reads "Idle, not listening".** An answer is stuck when the turn reads idle and 2 minutes have passed since the latest of three stored times: when the oldest held answer was made, the last wake, and the last signal. That one rule covers a turn whose end was never recorded, a wake that timed out or failed for good, a woken turn that left the answer lying, and a missing `codex`. It is worked out from the database, so a restart forgets nothing. Listing each cause would show some of them sooner, but every cause we failed to foresee would read "Idle" for good. **An interrupted session reads "Idle, not listening" at once,** answer or not: its mark is stored, and we know no wake will go out. The cost of the stuck rule is "Idle" for up to two and a half minutes first. It is about three and a half minutes when Codex's queue is locked and all three tries fail, and longer while a helper agent keeps sending signals after its parent stopped, which ends when the helper does. The other cost is a false "not listening" in the middle of a single command that runs over 30 minutes, whose answer arrives when it ends.
- **D15 Each host's skill has its own version, and Codex's hooks don't name theirs yet.** The version is made from the text that host's agent reads, so a change to Codex's parts doesn't send Claude Code sessions to load their skill again. Claude Code's version stays what it is today when the markers come in. Codex's copy carries its version from the start, but its deliveries leave the skill line out: Codex reads its own copy, which is only as new as the last by-hand `codex plugin add`, so after every update the line would tell agents to load a skill that hasn't changed for them. The line comes with the roadmap's next step, Connect Codex.
- **D16 An interrupted turn is over, and isn't woken.** Codex's `Interrupt` hook sends a signal of its own. The turn reads idle at once, instead of Working for up to 30 minutes, and `sessions.interrupted` stays set until the next signal that sets a turn. Codex holds a queued message after an interruption, so a wake would reach nobody, and each held one would run later as an empty turn on the owner's usage. Setting or clearing the mark sends `SessionChanged` by itself, and so does a change of the stored turn that a stale turn would hide. In each case the loop may now act, or the page may read differently, and nothing else says so. That costs an occasional extra page read, for Claude Code sessions too. The cost of the mark is a column, added by the previous change's migration while it is still unreleased, that answers wait for the owner's next message, and a page that says "not listening" after every interruption, which is true. If Codex starts running queued messages after an interruption, drop the check.
- **D17 The hooks plugin has six events, and the others are left out on purpose**, since adding one later costs the owner's trust again.

  | Event | Why It Is Left Out |
  |---|---|
  | `SessionEnd` | It can't tell us what the lock doesn't. It doesn't fire when the terminal closes or the process is killed, so silence doesn't mean open. It does fire when a chat nobody views is unloaded, so it doesn't mean closed for good. The lock is right in each case. The later live status step reads the lock too |
  | `PermissionRequest` | It can block or answer a permission, which is the owner's to give, and nothing here needs it. `PostToolUse` delivers moments later without that risk |
  | `PreCompact`, `PostCompact` | `SessionStart` runs with the source `compact` after a compaction |
  | `PreModelRequest`, `PostModelRequest` | They run on every model request, which is more often than answers need, and each would start a process |
  | `SubagentStart`, `SubagentStop` | A helper agent gets no answers and leaves the turn alone (D6) |

  `PreToolUse` was on this list, for the same risk, until the owner decided on 12/31/2026 that Keep Questions on Pages works in Codex from the start (D24). Its matcher keeps it away from every other tool.

- **D18 In Codex, `take` refuses to print more than Codex shows.** `take` marks an answer taken once it is written, and it can't see Codex cut the output afterwards. The rest of that answer would be lost to the agent. This is the normal road for a long answer, because the hooks send any answer over their limit to `take`. So when its output isn't a file, `take` prints whole answers up to 9,000 bytes and leaves the rest held, and for a first answer longer than that it takes nothing and says to write to a file. Codex's skill tells agents to always use a file and read it in parts, but a rule in a skill alone fails silently the one time it is skipped. It costs one repeat for a long answer. Claude Code's `take` is unchanged. The number is 9,000 because it fits every limit we know of: the 10,000 bytes a model unknown to Codex gets, with room for Codex's warning line and ours, and the usual 10,000 tokens even if every byte were a token. Something near the tested 40,000 characters would mean fewer repeats, but dense text (ids, code, other scripts) takes more tokens a character, and going over loses the middle of an answer without a word, while staying under costs one visible repeat. An agent that asks Codex for less output than usual, or an owner who sets a very low limit, can still have it cut, which the file avoids.
- **D19 One loop wakes the sessions of every host the service can wake.** Nothing in it names Codex. The host gives the command and says whether a session is open; the loop, `woken_ms`, the settle time and the stuck rule are shared. Checked against the direct push of [decision 0002](../../../docs/decisions/0002-wake-by-session-push.md), an opt-in for Claude Code that isn't built: it could use all of it, with the changes below. A push that Claude Code holds looks like a success, and the stuck rule shows that after 2 minutes. That change would still have to add four things of its own: its sending command, its setting, where the session's inbox address comes from, and a check that skips a session with a wait connected. It would also have to change two things here. `woken_by` gives one answer per host, and Claude Code would then have both ways at once. And D6's rule would have to cover Claude Code's helper agents, because a push, unlike a wait, is held back while the turn reads busy. The cost of sharing is two small types where one function for Codex would do. If a host turns up that can't be woken by running a command, widen `wake_command` then.
- **D20 Whether a session can be reached is its host's answer, given in one place.** `Reach` asks the host "since when can nothing reach this session?". Claude Code's answer is the time since its last wait ended. Codex's is built from its lock, its last signal, an interruption and a stuck answer. Today the answer is "a wait is connected" for everyone, which is wrong for Codex both ways: an open session would read as unreachable, and one running a useless `wait` as reachable. **These names stay:** `not_listening_since_ms`, `listening_changed` and the page's words "Idle" and "Idle, not listening". They say whether anything listens for the session's answers, not what, so they are true for both hosts, and a rename would touch the browser, the API and their specs for no gain to the owner. The comments beside them that say "wait" change. `Waiters` keeps its name, because it does count waits.
- **D21 The hooks go on carrying answers** (weighed 12/31/2026). The other design rings a bell only, and the agent always runs `take`. That has one path instead of two, and no answer in a place the agent may not read. But delivery through hooks was tested with a real Codex model, it saves a step for each batch, and the ledger and the size limits cover what can go wrong: what doesn't fit stays held. A wake already carries no answer. If answers shown by a hook turn out to be missed, let the hooks say only how many are waiting.
- **D22 A closed session isn't reopened by its own answers.** The other design reopens it for any answer, because Codex may close a chat a minute after the owner leaves it. A reopened Codex session has the owner's full access and nobody watching, so the owner's two keys stay ([rule 8](../../../docs/architecture/concepts.md#rules-that-hold-everywhere)). The cost is that an answer to a closed chat waits until the owner opens it. Task 8.3 shows how often chats really close. If that is most of the time, the step that brings reopening to Codex moves up; the keys don't go.
- **D23 No MCP at the center, and the service doesn't run the agents.** MCP could carry `publish` and `take`, but Codex documents no server message that starts a turn, so it can't wake a session. If it did, in the CLI and the desktop app, look again. Running the agents ourselves would show every state exactly, but a server of our own can't reach the sessions the owner opens in the desktop app (D1), so the owner would lose the windows they work in.
- **D24 Keep Questions on Pages works in Codex too, from the start** (owner, 12/31/2026). While the setting is on, a `PreToolUse` hook refuses Codex's two question tools, `request_user_input` and `request_user_input_async`, and SessionStart says that questions go on pages. It is the check Claude Code has, run by the same code; Codex's profile gives the tools' names and the two texts.
  - **Why now.** The hooks plugin can't change after its first stable release without all its hooks stopping until the owner approves them again ([tested](#the-question-check-in-codex)). The setting would otherwise have stopped working for the owner in the move to Codex.
  - **Which tools.** The plugin's matcher is `^request_user_input`, open at the end, because it is frozen and Codex may add another tool of that family. The binary, which can change with any update, refuses only the two names it knows. No permission request, plan approval or shell command matches.
  - **It fails open.** With the setting off, unread or unclear, or the service down or slow, the hook prints nothing and exits 0, and Codex shows the question as usual.
  - **The reason stands alone.** An agent may ask before it has read the skill, so the reason says where the question goes, that the skill says how, and that the answer comes to this session.
  - **Cost.** One more hook to approve, one short process for each question, and up to 3 s before a question shows when the service hangs.
  - **What would reopen it:** Codex renames the tools. The check then stops without a word, as Claude Code's would, and a new name outside the matcher needs a new plugin.

## Global Constraints

- **Hooks plugin**, in `codex/hooks-plugin/`, name `agent-office-hooks`, version `1.0.0` for good. Each command is exactly this, with the event's name:

  ```sh
  PATH="$PATH:$HOME/.local/bin" agent-office hook --host codex <event>
  ```

  Events `session-start`, `user-prompt-submit`, `post-tool-use` (matcher `*`), `stop` and `interrupt`. `timeout` 10, and 3 for `interrupt`, the most Codex allows. `additionalContextLimit` 5000 on the first three. No `statusMessage`.
- **Layout** of `<home>/codex-plugins/`: `.agents/plugins/marketplace.json`, `agent-office-hooks/` and `agent-office/`, each with its manifest twice: `plugin.json` at its root, which OpenAI's plugin guide now asks for, and `.codex-plugin/plugin.json`, which the guide keeps as a fallback. The hooks plugin's root manifest must name its hooks file, under `extensions."com.openai".hooks` ([tested](#both-plugins-added-by-hand)). Folders 0700, files 0600, swapped in one step.
- **Delivery limits, Codex.** 12,000 bytes as context, 6,000 as Stop's reason, 8 answers. That is 2.4 bytes a token against limits of 5,000 and 2,500, so dense text still fits. An answer cut to a preview would already count as taken.
- **Delivery limits, Claude Code.** Unchanged: 9,000 UTF-16 units, 8 answers.
- **Hook timing, both.** 3 s a request, 6 s before the write, 3 s for the ack. `interrupt` sends one request with 2 s in all, so it ends inside its 3 s.
- **`take` in Codex.** At most 9,000 bytes, line ends included, unless stdout is a regular file.
- **Wake message**, exactly:

  ```text
  agent-office: answers are waiting for this session. If none came with this message, run `agent-office take --host codex` and act on each.
  ```

- **Wake command.** `<codex> queue --thread <session> --message <message>`. Working folder: the user's home. Input, output and errors: null. Own process group. `PATH`: always the three folders below and then `/usr/bin:/bin:/usr/sbin:/sbin`. Removed always: `CODEX_HOME`, and every host's session variables, today `CODEX_THREAD_ID`, `CODEX_SESSION_ID`, `CLAUDE_CODE_SESSION_ID`.
- **Finding `codex`.** `<user home>/.local/bin`, `/opt/homebrew/bin` and `/usr/local/bin`, in this order and nowhere else (D10). The copy inside the desktop app isn't used, since its place isn't documented.
- **Wake timing.** Settle 3 s after the last signal; limit 20 s, and 2 s once the service is stopping; "out" for 2 minutes, which is also when an answer is stuck; recheck 30 s; 3 tries. The 30 s timer runs while an answer is held for any session of a host the service wakes, looked at before or not, and not otherwise.
- **Session id.** Only a UUID (36 characters, hex and `-` in the usual places) reaches the command, because `--thread` also takes a session's name.
- **Log codes.** `woken`, `wake_failed`, `wake_timeout`, and held back as `wake_out`, `settle`, `closed`, `no_session_records`, `liveness_unknown`, `no_program`, `bad_session_id`, `other_codex_home`, `update_hold`, and two that a normal install never meets: `no_home` (the service has no `HOME`, so there is no folder to run in) and `no_host`. Ids and codes only.
- **CLI codes.** `wait_not_needed` and `answer_too_long` (exit 3), `hooks_not_heard` and `more_held` (exit 0, stderr).
- **No schema change.** `answers.woken_ms` (D8) is there since 0015, which [`add-answer-wake-column`](../archive/2027-01-01-add-answer-wake-column/) brought to `main` by itself, for 0.4.0 (owner, 1/1/2027). It is NULL until a wake covers the answer. `sessions.woken_ms`, `sessions.interrupted` and `sessions.outer_session` exist since 0012.

## How a Wake Runs

1. The loop wakes on `AnswerChanged` to Held, `SessionChanged` to idle, `Resync`, start, or its timer.
2. It reads the candidates: sessions of hosts the service wakes that have sent a signal, a stored turn of idle that wasn't interrupted, no open run, and a Held answer no wake has covered (D8).
3. For each it checks, in this order: the update hold, whether a wake is out, the settle time, whether the host can build its command (`bad_session_id`, `other_codex_home`, `no_program`), and whether the host says the session is open. One held back is looked at again after 30 s, or when its settle time ends. Settling means `|now - last signal| < settle`, the same shape as `wake_out`: a small step back of the clock doesn't skip it, and a large one doesn't hold a wake back for hours.
4. `begin_wake` repeats step 2 for that session in a write transaction, checks again that no wake is out, and sets the session's `woken_ms` and the mark on each answer it covers. If it says no, nothing runs.
5. The command runs. Exit 0 is done; it says the message is queued, not that the session is open, which is why the lock is checked just before. A locked queue database makes the command wait 16 s and exit 1 with nothing sent, so the limit is 20 s: that case then ends by itself and is tried again. A shorter limit would kill it, count it as sent and never try again. Past 20 s we can't know, and a timeout counts as sent, because a repeat costs the owner's usage and the page shows the stuck answer anyway. A failed start or a non-zero exit calls `cancel_wake` and tries again after 30 s; the third failure leaves the time and the marks set. An error exit almost always means that nothing was sent (D8 names the exception). A command that a signal ended counts as sent, for the same reason as a timeout: nobody can tell how far it got.
6. On each look the loop also reads the sessions with a stuck answer (D14) and sends one `ListeningChanged` for each new one. What it has already sent is kept in memory. After a restart it sends once more, which only makes a page read again.

A wake that crosses a hook's delivery costs one short turn with nothing to do. That can't be prevented, because Codex can't take a message back; steps 3 and 4 keep the gap to milliseconds.

If the service is down when the woken turn starts, the hook gives nothing, and the message itself tells the agent to run `take`.

### An Ordinary Stop

Every update restarts the service, so a stop in the middle of a wake is ordinary, and it must neither lose the wake nor repeat it. From the stop signal on (SIGTERM, SIGINT or an update's restart):

| Where the Wake Is | What Happens |
|---|---|
| Not begun | It never begins. A look under way is dropped; it has written nothing. The next start looks again |
| Begun, and its command not started | `cancel_wake` takes it back before the service exits, so its answers are due again and the next start wakes the session. The loop asks between `begin_wake` and starting the command. An update's hold is asked there too, with the same result |
| Its command is running | It counts as sent, and the next start doesn't repeat it. The command gets 2 s to end by itself. If it ends with an error in that time, almost certainly nothing was sent, so it is taken back like any failed wake, and the next start tries again, with three tries of its own. If it is still running after 2 s, its process group is killed and the marks stay |

**How long shutdown may wait.** 2 s for the command, beside the 5 s that the reopen runner may take and not after them. `codex queue` returns in 32 to 62 ms, so 2 s is met only by one that hangs or by a locked queue. Taking a wake back is one write, which waits up to 5 s for the database like any other. All of it fits launchd's 20 s.

**Why the command doesn't outlive the service.** Nobody would be left to end it at its 20 s. **Why shutdown doesn't wait those 20 s out:** each update would then hang on one stuck command, and launchd would kill the service at that very moment. The cost: a wake that meets a locked queue just as the service stops is lost, like one that times out. Its answers come with the next hook or the next answer's wake, and the page says "not listening" after 2 minutes.

## Interfaces

### What This Needs From `serve-several-agent-hosts`

`HostId`, `Hosts`, `HostTools` and `tools()`, the `host` field on signals and publishes, `RunCandidate.host`, `sessions.host`, `sessions.woken_ms`, `sessions.interrupted` and `sessions.outer_session`. Checked on 12/31/2026 against `main` at `3bb0f90b`, which holds that change: each one is there under this name. `answers.woken_ms` comes from `add-answer-wake-column`. Both are in 0.4.0.

### Group 1: Shared Hook Code

Consumes `HostTools`. Produces:

```rust
// crates/agent-office/src/host/hooks.rs
pub struct Limit { pub max: usize, pub measure: fn(&str) -> usize }
pub struct Profile {
    pub host: &'static str,
    pub events: &'static [HookName],                   // the hooks it runs; `interrupt` is Codex's alone
    pub context: Limit,
    pub stop: Limit,
    pub helper_keeps_turn: bool,
    pub waits: Option<WaitAdvice>,                     // Stop's two texts about a background wait, or None
    pub questions: Option<QuestionCheck>,              // Keep Questions on Pages; None for a host without the check
    pub take: &'static str,                            // the command the "more answers" line names
    pub resolve: fn(&Input) -> Result<Origin, CliError>, // session, folder, records folder, host_ref
    pub unattended: fn() -> bool,
    pub skill_version: fn(&Path) -> Option<String>,    // of this host's own skill; None for Codex for now (D15)
    pub session_start_text: fn(held: u64) -> Option<String>,
}
pub fn run(profile: &'static Profile, event: &str) -> ExitCode;
pub struct WaitAdvice { pub start: &'static str, pub restart: &'static str } // the texts stay in the binding
/// Which tool calls ask the owner something, and SessionStart's line. The shared code reads the setting.
pub struct QuestionCheck { pub refusal: fn(&[u8]) -> Result<Option<String>, CliError>, pub start_line: &'static str }
pub struct Origin { pub session: SessionId, pub folder: PathBuf, pub records_dir: PathBuf, pub host_ref: Option<String> }
// A signal names `host` only when it isn't `default_id()`, so Claude Code's stays byte for byte today's.
// crates/agent-office/src/host/delivery.rs: today's delivery_text, taking a &Limit and the host's take command.
// Limit is defined there, and hooks.rs exports it.
```

### Group 2: Codex Binding

Consumes Group 1. Produces `host/codex/{mod,env,hook,liveness,wake}.rs`, `Codex` in both lists, and on `AgentHost`:

```rust
fn woken_by(&self) -> WakeBy;           // WakeBy::Agent (Claude Code) or WakeBy::Service (Codex)
fn can_resume(&self) -> bool;           // false for Codex
/// The whole command: program, arguments, environment. Err is the code it is held back with.
fn wake_command(&self, target: &WakeTarget) -> Result<tokio::process::Command, &'static str>;
/// Since when nothing can reach this session; None while something can. Pure but for the liveness check.
fn unreachable_since(&self, facts: &ReachFacts) -> Option<i64>;

pub struct WakeTarget<'a> { pub session: &'a SessionId, pub records_dir: &'a Path, pub home: &'a Path,
    pub folders: Option<&'a [PathBuf]> } // where to look for the program: the test hook's, else the host's own
pub struct ReachFacts<'a> { pub session: &'a SessionId, pub records_dir: Option<&'a Path>,
    pub home: Option<&'a Path>,         // the user's
    pub no_wait_since_ms: Option<i64>,  // None while a wait is connected
    pub last_hook_ms: Option<i64>, pub interrupted: bool, pub stuck_since_ms: Option<i64>, pub started_ms: i64 }
```

Group 2 builds `can_resume`. The program search and the `PATH` are one file for both hosts, `host/program.rs`, moved from Claude Code's `resume.rs`. They share the three usual folders. Only Claude Code's reopen also uses the reported `PATH`; that it does is a known gap in `docs/architecture/README.md`, left for a change of its own. The other three and `wake.rs` come with their first user: `woken_by` in 3.6, `wake_command` in 6.1, `unreachable_since` in 7.1.

`AgentHost` also gives `session_vars()`, the variables that name its sessions, and `Hosts::session_vars(except)` lists them for every host but one. A reopened run is started without the other hosts' (group 3's review); the wake command, without any host's.

`HostTools` gains `hook_profile(&self) -> &'static Profile`. `run_integration_hook` in `host/mod.rs` finds the host by `--host` and runs its profile.

A comment outside `src/host/` can't cite this change by its name, because the seam test finds "codex" in it.

`resume_command` returns an `Option`, `None` for Codex. Codex gives no session label of its own, no link, no message address and no record age. `Liveness` gains `Unknown`, for a check that failed; the runner treats it as `Open`.

### Group 3: CLI

Consumes Group 2's `HostTools`. `host/hooks.rs` finds the outer id with `session_from_env` of every host but its own; a malformed one is left out, so the hook still delivers. With three hosts there could be two outer ids, and this would need a list. Produces:

```rust
// crates/agent-office/src/cli/mod.rs
pub struct Caller { pub host: &'static dyn HostTools, pub session: String }
impl SessionArg { pub async fn resolve(&self, client: &Client) -> Result<Caller, CliError>; } // --session and --host
/// Pure: the flags and each host's own session id in, the choice out.
pub fn pick_host(flag: Option<&str>, session: Option<&str>, found: &[(&'static str, Option<String>)]) -> Pick;
pub enum Pick { Host(&'static str, String), AskService(Vec<(&'static str, String)>), Refuse(PickError) }

// crates/ao-core/src/sessions.rs
pub enum Inner { Is(SessionId), Unknown, Contradiction }
pub fn inner_session(&self, a: &SessionId, b: &SessionId) -> Result<Inner, Error>; // one read; D3's rule
// record_signal gains `outer: Option<&SessionId>`, stored on every call, None included.

// POST /signals gains `outer_session?`; missing means none and clears it. Hooks never send null.
// GET /inner-session?a=&b=  ->  {"inner": "<id>"} or {"inner": null, "reason": "unknown" | "contradiction"}
```

`HostTools` gains `can_resume()`, `wait_refusal() -> Option<(&'static str, &'static str)>` (code and detail), `hooks_not_heard(heard: bool) -> Option<&'static str>` (the detail; `None` for Claude Code, so `publish` reads no status there) and `take_limit() -> Option<usize>` (bytes; `None` for Claude Code). `unattended()` goes: `wait_refusal` covers it. `take` passes `claim_write_ack` a renderer that keeps the longest run of whole lines from the first that fits; what it leaves out is released, as today.

### Group 4: Plugins and Skill

Consumes `HostTools`. Produces `codex/hooks-plugin/`, `codex/skill-parts.md`, `host/skill.rs`, `host/plugin_files.rs` (today's build, swap and sweep, taking a folder name and a builder) and `host/codex/plugin.rs`. Codex's `needs_write` is true when the skill plugin is missing or at another version; its `refresh_integration` returns no warnings and runs nothing. The hooks plugin's three files are embedded by name, not as a folder, so a stray file beside them in a checkout can't get into a plugin that never changes. The compiler watches files embedded that way, so `build.rs` stays as it is.

```rust
// crates/agent-office/src/host/skill.rs
/// One host's skill, still `unstamped`. No parts: the source without its markers. With parts: each marked part, and the
/// description line, replaced by the part of the same name. Err on any marker or name that doesn't match up.
pub fn build(source: &str, parts: Option<&str>) -> io::Result<String>;
/// Today's `stamp_skill`, given the built text, so the version is counted per host.
pub fn stamp(built: &str) -> io::Result<String>;
// host/claude_code/plugin.rs and host/codex/plugin.rs: pub fn skill_text() -> io::Result<String>, for the plugin and the tests
```

**Markers.** In Codex's file each opening marker also holds the first 8 hex digits of the SHA-256 of Claude Code's part of that name: `<!-- host:<name> <hash> -->`. `build` ignores it; a test compares it, and when it differs, names the part and the new hash. A marker alone on its line goes together with that line; any other goes by itself. Parts don't nest. `codex/skill-parts.md` uses the same markers, one part after another, and text outside them is an error. An empty part is allowed and means that Codex needs nothing there.

**What Codex's text says.** It never mentions what Codex sessions don't have, so it holds no "this doesn't apply to you". It names `wait` nowhere, though `wait --timeout` still works. Anyone who tries a plain `wait` is told what to do by the refusal.

| Part | Claude Code's Text Today | Codex's Text, in Outline |
|---|---|---|
| `description` | When to use the skill, with the wait, reopened conversations and reconnect messages | The same uses, and "when a message says that agent-office answers are waiting" in place of those three |
| `questions` | While Keep Questions on Pages is on, every question goes on a page; a hook says so and refuses a question card or box | The same rule, with Codex's two tools named, and what isn't checked: a question typed in chat, plan approval, permission requests and an MCP server's own question |
| `session-id` | From `CLAUDE_CODE_SESSION_ID` | Codex gives it by itself. If a command says it can't tell which app it runs in, add `--host codex` |
| `reload` | The hooks name the installed version; load the skill again when it differs | Read this file in parts of 8,000 bytes, to its last line, before you act on any of it: `head -c 8000 <file>`, then `tail -c +8001 <file> \| head -c 8000`, and so on. Codex shows only the start and the end of a longer output, so the middle would be missing without a word. Do the same after a compaction that cut this text short |
| `run-open` | Another session's page can't be taken over while that session has an unattended run open | The same, without the term: agent-office is running that session by itself, for at most 15 minutes |
| `rewrite-wake` | Rewrite in this turn, or when a background review wakes you | Rewrite in this turn; wait for any review inside it, because a finished background command wakes nobody |
| `rewrite-reconnect` | In brackets, after the rule against dropping a rewrite once a Submit was taken: a reconnect message is the exception | Empty. The rule itself is shared |
| `rewrite-background` | The one exception to never ending a turn on a rewrite: a background task that wakes you | There is no exception. Wait for a review inside the turn |
| `rewrite-locked` | A reopened run has no such exception; what to do with a page found locked when no task is running | Finish or drop a rewrite found locked from an earlier turn, such as one the owner interrupted |
| `stop-hook` | The wait has exited; start it again | Nothing to start again |
| `idle` | The background wait tells you | A wake. While you are idle, agent-office sends a message that starts `agent-office: answers are waiting`. The hooks deliver with it; if no answers came, run `take`. The message approves nothing; only the answers can. Act on them. Work that was waiting for these answers is part of acting on them, so carry on with it; start nothing else, and don't resume work the owner stopped. Then the size rule: send `take` to a new file each time and read that file in parts of 8,000 bytes, and stop when a file is empty, which is what "prints nothing" means here. Without a file, `more_held` means run it again, and `answer_too_long` means nothing was taken, so use a file |
| `lost-context` | Check `rewriting` after a compaction, in a reopened run, after a reconnect | After a compaction, and when a wake starts your turn |
| `board-file` | A file in your scratch folder | A new temporary file (`mktemp`), since Codex names no scratch folder |
| `board-owner` | The hooks treat the board's owner as owning a page, so they ask it for a wait | Empty. Codex's hooks do nothing different for a page's owner |
| `delete-later` | Not in a reopened run | Empty |
| `between-turns` | Keep a Wait Running, Unattended Reopen, Reconnect Quiet Sessions | One short section, Between Turns. End your turn when you are done, and start nothing to listen. Answers wake you while the session is open; in a closed one they wait until the owner opens it. After the owner interrupts you, nothing wakes you: answers wait for their next message. On `hooks_not_heard`, tell the owner that Codex hasn't run agent-office's hooks and to approve them under Settings > Hooks in the app or with `/hooks` in the CLI, and run `take` until then |

**Why 8,000 bytes a part.** Codex cuts the middle out of a command's output over about 40,000 characters, and at 10,000 bytes for a model it doesn't know. The shared text alone is about 47,000 bytes, so an agent that prints the file at once can miss a rule in the middle and not know it. The `reload` part starts about 1,200 bytes in, so even a cut copy shows it. Codex's built skill is 55,126 bytes, so the cost is seven short reads each time the skill is loaded, and an eighth that comes back empty and says it was the last. Splitting the skill into files would need fewer, but it changes Claude Code's skill too (D12).

**Images** need no part. Mock-Ups names no app: the agent makes an image file, adds it with `agent-office asset add` and publishes its id. Task 8.3 does it once in Codex.

### Group 5: Store

```rust
// crates/ao-core/src/sessions.rs
pub struct WakeCandidate { pub session: SessionId, pub host: HostId, pub records_dir: PathBuf,
    pub path_env: Option<String>, pub last_hook_ms: i64, pub woken_ms: Option<i64> }
impl WakeCandidate { pub fn wake_out(&self, out_ms: i64, now_ms: i64) -> bool } // begin_wake asks it too
pub struct WakeMark { pub at_ms: i64, pub before: Option<i64> }
pub fn wake_candidates(&self, hosts: &[HostId]) -> Result<Vec<WakeCandidate>, Error>;
pub fn begin_wake(&self, session: &SessionId, out_ms: i64, now_ms: i64) -> Result<Option<WakeMark>, Error>;
pub fn cancel_wake(&self, session: &SessionId, mark: &WakeMark) -> Result<(), Error>; // clears the marks of at_ms; the session's time only while it is at_ms
/// Sessions of these hosts with a Held answer.
pub fn sessions_holding(&self, hosts: &[HostId]) -> Result<Vec<SessionId>, Error>;
// publish clears the marks of a page's answers when it changes the owner (crates/ao-core/src/pages.rs).
// Signal gains Interrupt => "interrupt": turn idle and interrupted = 1. Any other signal that sets a turn sets it to 0.
// OwnerStatus (in crates/ao-core/src/model.rs) gains, all #[serde(skip)]: host: Option<HostId>, records_dir: Option<PathBuf>, interrupted: bool, and
// waiting_since_ms: Option<i64>, the latest of the oldest Held answer's made_ms, woken_ms and last_hook_ms;
// None with nothing held.
```

### Group 6: The Wake Loop

Consumes Groups 2 and 5. Produces `service/waker.rs`: `WakeConfig::from_vars`, `spawn(store, &bus, config, hosts, runner) -> Waker`, and the one place the stuck rule is written:

```rust
/// waiting_since_ms, once the turn reads idle, no run is open and out_ms has passed since.
pub fn stuck_since(owner: &OwnerStatus, out_ms: i64, now_ms: i64) -> Option<i64>;
// impl Waker: pub async fn shutdown(self); beside RunnerHandle::shutdown, not after it
// Hosts gains woken_by_service(&self) -> Vec<HostId>
```

The loop reads its sessions afresh after each wake, because a wake can take 20 s and the others may have moved on. Failed tries are counted in memory, per session, for as long as it has an answer held. The `ListeningChanged` of step 6 comes with 7.1, which gives it something to read.

### Group 7: Reachability

Consumes Group 2's `unreachable_since` and Group 6's `stuck_since`. Produces `service/reach.rs`, the only code outside `waiters.rs` that reads the wait counts:

```rust
pub struct Reach { /* waiters, hosts, out_ms */ }
impl Reach {
    pub fn fill(&self, session: &SessionId, owner: &mut OwnerStatus);      // the three owner reads
    pub fn has_wait(&self, session: &SessionId) -> bool;                   // GET /sessions/{id}
    pub fn lacks_a_wait(&self, session: &SessionId, host: Option<&HostId>) -> bool; // quiet sessions
}
```

As built:

- `Reach::new` takes the waiters, the hosts, the user's home and the stuck time. The service's start comes from `Waiters::started_ms()`, so there is one such time.
- The loop's `ListeningChanged` for a session it finds closed is sent for every reason to hold a wake back that doesn't pass by itself (all but `update_hold`, `wake_out` and `settle`), since the page may read the same there. Naming the host's own codes in the loop would have put the host's name in it, and one extra `ListeningChanged` only makes a page read again. It is sent once, until the session is found open or holds nothing. A session that is both closed and stuck gets one for each.
- An open session whose turn still counts as busy but has gone stale, or for which no `codex` is found, reads "Idle" until an answer is stuck. That is D14's cost, and the page then says so within two and a half minutes.
- In the browser tests, a helper process (`perl`) holds the lock, and the harness refuses to hold one for a service without test hooks, which could start the real `codex`.
- The contract page for agent hosts changed in more places than planned. Its table of methods had to gain the new ones (`woken_by`, `wake_command`, `unreachable_since`, `can_resume`, `wait_refusal`, `hook_profile`, `hooks_not_heard`, `take_limit`) and lose `unattended`, and its paragraph on the hooks said that they have no method, which the shared `Profile` ended.
- The install steps ask for the `codex` command even where only the desktop app is used, because the wake doesn't use the copy inside the app.

`fill` gathers the facts, asks the session's host and writes the answer. `Waiters::fill` goes. A session whose host isn't built in gets `no_wait_since_ms`, as today. Codex's lock check opens one file and takes microseconds, so it runs in the handler.

## Edge Cases

| Case | What Happens |
|---|---|
| Hooks not trusted yet | The session publishes and gets `hooks_not_heard`, which tells the agent what to ask the owner. The page reads "Idle, not listening". No wake. Answers are held, and `take` works |
| Trust lost later | Codex skips the hooks silently, so the turn never reads busy again. The next publish says `hooks_not_heard`, in its softer words. A wake still works, through `take` |
| The Claude Code plugin is also in Codex (the stopgap) | Its hooks mark the session as Claude Code's and race with ours. The install steps remove it first |
| The service restarts as a turn ends | The turn stays busy in the store. It reads Working for up to 30 minutes, then "Idle, not listening" if an answer is held. The owner's next message brings it |
| A turn is interrupted | D16. The page reads "Idle, not listening" at once. If the hook misses its 3 s, as the row above |
| A command runs for over 30 minutes | The turn reads idle. A held answer reads as undelivered, and arrives when the command ends. A publish after it gets the softer `hooks_not_heard` |
| A woken turn leaves the answer held | No second wake for it. The page says "not listening" 2 minutes after that turn's last hook. The next answer brings a wake for both |
| Both apps' ids are present and hooks aren't approved yet | Refused, naming `--host`. With the flag it publishes, and `hooks_not_heard` says what to do |
| A session inside another, between an app swap and the restart | The old service refuses `outer_session`, so that session's hooks deliver nothing until the restart. Answers stay held. No other session is affected |
| Both ids are present and the service is down | Exit 4, as for any command that needs it |
| Both ids are present and the service is older than the CLI | It doesn't know the route, so it can't tell: refused. It ends when the service restarts |
| `codex exec` | Hooks deliver during the run. Afterwards its lock is free, so no wake. The 3 s settle keeps one from going out while it exits |
| A forked chat | Its own id and its own pages. The original's pages and answers stay with the original |
| `/clear` | A new session id. The old session's answers stay held for it, as in Claude Code |
| A page taken over by a Claude Code session | It and its answers follow the new session, which is woken its own way |
| An answer made by an agent | Wakes the session like any other, as it wakes a Claude Code session's wait |
| `codex` uninstalled, or installed outside the three folders | `no_program`. The answers stay held, and the page says "not listening" after 2 minutes |
| A session with a custom `CODEX_HOME` | `other_codex_home` (D10). It publishes and its hooks deliver. No wake, and the page reads "Idle, not listening" |
| An agent signals for another session with a folder of its own | That session is held back until its own next hook, which reports the right folder |
| The Mac sleeps after a wake | Codex reads its queue on waking. A newer answer may then cause a second wake, and one short turn |

## Upgrade and Way Back

- **Upgrade.** No schema change. The start after a self-update writes `<home>/codex-plugins/`. Nothing happens in Codex until the owner adds the plugins.
- **If the build fails to start** after an update from the menu bar, with `agent-office update` or by itself, the start guard puts the previous app back, because the schema hasn't moved. That holds only if the previous app already has the column `answers.woken_ms`: 0.4.0, or a prerelease that has it. Whoever comes from an older version moves the schema with this update, and gets the one "Update couldn't start" notice instead.
- **Going back by hand** works as far as 0.4.0, and no further: an older build refuses the database. 0.4.0 ignores Codex's hooks (they exit 0) and sends no wakes, so answers for Codex sessions stay held. Remove the two plugins from Codex if they are in the way.
- **What going back by hand can leave behind.** 0.4.0 doesn't clear the mark on an answer when another session takes over its page. If that session is a Codex one, and the owner then updates again, the answer looks as if its wake had been sent, and it gets none. Nothing is lost or sent twice. For the owner it means that one page reads "Idle, not listening" after about 2 minutes, and the answer comes with their next message to that session, or with the wake for their next answer. It is rare: 0.4.0 doesn't know Codex sessions, so one can only take a page over there with `--session` and its id, given by hand. A Claude Code session isn't affected, because nothing reads the mark for it. So nothing guards against it.

## Assumptions

- **This change merges only after 0.4.0 is released.** Merged before, it would be part of 0.4.0, whose notes say that Codex isn't supported yet, and that release would freeze the hooks plugin before task 8.3.
- **This change ships as 0.5.0.** The owner decided only that it goes into the version after 0.4.0 (1/1/2027). The number is the planning agent's assumption, for the owner to confirm with the release. If it is another one, rename `docs/releases/0.5.0.md` and change the version in its links and in Install for the First Time.
- Codex takes the lock again when a closed chat is opened. The source says every writer does; task 8.3 checks it in the window.
- The owner's Homebrew `codex` and the app's own engine keep sharing the queue. They did on 12/31/2026.
- `$HOME` is set in Codex's hook shell. If not, the command still finds `agent-office` on `PATH`.

## Ordering and Overlap

| Work | What to Do |
|---|---|
| `serve-several-agent-hosts` | Merged (12/31/2026) |
| `add-answer-wake-column` | Merged (1/1/2027). It took migration 0015 out of this change, so that 0.4.0 carries it. This branch uses `main`'s copy of the file as it is |
| `separate-yes-no-from-choices` | Merged (12/31/2026). It added 22 lines to `SKILL.md` and changed six, none of them inside a part, so both hosts get its text. The counts in D12 and Group 4 were taken again after it |
| `change-page-type` | Merged (12/31/2026), with migration 0013. It changed `SKILL.md` outside every part, so both hosts get its text |
| `ask-on-pages` | Merged (12/31/2026), with migration 0014. Its `pre-tool-use` hook and SessionStart line run through `host/hooks.rs`, as a `QuestionCheck`, which Codex's profile has too (D24). Its passage in `SKILL.md` is the part `questions` |
| `add-cover-frame` | Merged (12/31/2026). It changed `SKILL.md` outside every part, so both hosts get its text |
| `show-any-page` | Either order works. If it lands first, this change takes over its Codex part: `specs/codex-plugin/spec.md` and Group 4 of its tasks |

## Review Focus

- **No second path to "can it be reached".** `Waiters` is read in `reach.rs` and nowhere else.
- **Never two wakes for one answer**: the transaction in `begin_wake`, the crash between it and the spawn, the retry path, a lease that ends, and a takeover.
- **Never into a turn, a closed session or a doubt.** Read the candidate query and the order of checks.
- **Nothing leaks** into the arguments, environment or log.
- **No test can reach a real Codex session.** Look for any path that finds `codex` with test hooks on.
- **Claude Code's hook output is byte-identical** after Group 1, and to `main`'s after the merge that brought `ask-on-pages`. No expectation in `hooks.rs` changes.
- **The frozen plugin.** Check it as if it could never be fixed: quoting, `PATH`, timeouts, limits, and the events left out (D17).
- **No way to be stuck and read "Idle".** Look for one that `stuck_since` misses.
- **`take` never acks an answer it didn't print whole**, on every path.
- **Codex's skill and the CLI agree** on every command and code.
- **Each host's skill reads as one text.** Read both built files from top to bottom, not the source: no sentence that starts in one app and ends in the other, no pointer to a section that isn't there.
- **No rule is lost in Codex's parts.** Compare the four `rewrite-*` parts with Claude Code's, in the sentences around them.

## One App Inside the Other

Task 3.1, run 12/31/2026 with `codex-cli 0.180.0` and Claude Code 2.1.358: headless runs with scratch homes, a fake local model, no login, and a macOS sandbox that allowed no network but this Mac's own and no read of the owner's folders for either app. Each app's hooks wrote only the ids below.

| Case | Hook's Id on Stdin | The Other App's Id in the Hook | A Command Inside Sees | Result |
|---|---|---|---|---|
| Codex started by a command of Claude Code | Its own, in all four hooks | Claude Code's session, in all four | Both ids | Passes |
| Claude Code started by a command of Codex | Its own, in all four hooks | Codex's session, in all four | Both ids | Passes |
| The outer session's own hooks, before and after, both ways round | Its own | None | Only its own | Passes |
| A helper agent in Codex, inside Claude Code | The parent's, with an `agent_id` | Claude Code's session | Both; `CODEX_THREAD_ID` is the helper's own | Passes |
| A helper agent in Claude Code, inside Codex | The parent's, with an `agent_id` | Codex's session | Both | Passes |
| A chat on a shared Codex server started with a made-up `CLAUDE_CODE_SESSION_ID` | The chat's own | The made-up id | Both ids | Passes |

Two more things it showed. Codex doesn't set `CODEX_SESSION_ID` or `CODEX_THREAD_ID` for its own hooks, so one found there is always another session's. And a Codex helper agent runs `UserPromptSubmit` too, with its `agent_id`. The desktop apps weren't tried.

## Both Plugins Added by Hand

Task 4.1, run 12/31/2026 with `codex-cli 0.180.0` on a scratch `CODEX_HOME`, with no login and no model turn: only `codex plugin` commands.

| Step | Result |
|---|---|
| `codex plugin marketplace add <folder>`, laid out as in Global Constraints | Added as `agent-office-codex`. The `.codex-plugin/` layout stands; the `.claude-plugin/` one isn't needed |
| `codex plugin add agent-office-hooks@agent-office-codex`, then `agent-office@agent-office-codex` | Both added. Codex keeps its own copy of each, by version |
| `codex plugin list --json` | Both `installed` and `enabled`, at `1.0.0` and at the skill plugin's version |
| `config.toml` | Names the marketplace and both plugins, and holds nothing about trust |
| The skill plugin at another version, then the same `codex plugin add` again | Codex's copy is the new version, and its copy of the hooks plugin isn't written again |
| Each command in `hooks.json`, run by `sh`, `zsh` and `bash` with a stand-in only in `~/.local/bin`, and a space in the home's path | The stand-in gets `hook --host codex <event>` and the stdin |

Run again after task 4.4, on the folder the binary writes and a new scratch `CODEX_HOME`: the marketplace and both plugins are added, installed and enabled, and Codex's copy of the hooks plugin is the same byte for byte.

**Two manifests.** Tested 12/31/2026 on 0.180.0 with a scratch home, a fake model and `hooks/list`. In every row both plugins were added, listed and enabled the same, the skill was found, and Codex gave no warning.

| Manifests in the Hooks Plugin | Hooks Codex Lists and Runs |
|---|---|
| `.codex-plugin/` alone | All five it had then |
| One at the root, with or without `.codex-plugin/`, naming no hooks | **None** |
| Both, with `hooks` named only in `.codex-plugin/` | **None** |
| Both, with `extensions."com.openai".hooks` at the root | All five |

So both ship, in the last form. The root one is there because the plugin can't change once it is frozen, and Codex may one day stop reading the fallback. The cost is that an engine which reads the root manifest but not that extension would run no hooks and say nothing. The two files aren't two safety nets: an engine that reads the root manifest uses that one, and the old file helps only an engine that doesn't. So 8.3 sees every hook run in the desktop app, whose engine is another build, before the stable tag that freezes them. If any doesn't run there, `.codex-plugin/` ships alone.

Not shown by this: that the app offers the hooks for trust, or that its own engine reads this layout. Task 8.3 shows both.

## The Question Check in Codex

Tested 12/31/2026 with `codex-cli 0.180.0`: offline, a scratch `CODEX_HOME`, no login and a fake model that calls the tool, on an app server chat and in the terminal app. The hook was first a stand-in, then this build's binary with the plugin's own files and a real service on a scratch home.

| Question | Result |
|---|---|
| Does `PreToolUse` fire? | Yes, for both tools, in Default and Plan mode, and when a script calls `tools.message_user__request_user_input`. `tool_name` is the plain name. `permission_mode` says `default` in Plan mode too |
| What does a refusal do? | The question never shows. The model gets `Tool call blocked by PreToolUse hook: <reason>` and the turn goes on. The terminal shows "Blocked by hook" and the reason |
| And when the hook fails? | The question shows as usual after an empty output, exit 1, broken JSON or a timeout |
| Which other calls start it? | None: not a shell command, `apply_patch`, `view_image`, `request_permissions` or an MCP tool |
| This build, setting on | Both tools refused; a permission request shown |
| This build, setting off, and with the service stopped | Both questions shown |
| The event added to a plugin whose five hooks were trusted | All five read `modified`, and none ran |

**What it can't stop:** a question typed in chat, "Implement this plan?", an MCP server's own question, and the approval of an MCP tool, which can come through the same message as a question but starts no hook.

**Unproven:** the desktop app, whose engine is another build; whether an agent in Plan mode can publish a page after a refusal; whether a real model goes on to publish a page; a real helper agent's question; and a `codex exec` run, where nobody would answer a page, since Codex gives a hook no sign that nobody attends. Task 8.3 covers the first two.

## Baseline

Run 12/31/2026 on a Mac, before any code. The code is `main`'s at `3bb0f90b`.

| Command | Result |
|---|---|
| `cargo fmt --check` | Passes |
| `cargo clippy --all-targets -- -D warnings` | Passes |
| `cargo test` | 1088 passed, 0 failed, 3 ignored |
| `pnpm --dir web typecheck`, `build`, `test`, then `cargo build` | Pass; 643 unit tests in 89 files. The build goes first because some unit tests read `web/dist` |
| `pnpm --dir web e2e` on the installed Chromium build 1243, no download | 671 passed, 3 failed |
| `git diff --exit-code origin/main -- plugin/hooks plugin/.claude-plugin plugin/skills/agent-office/examples macos .claude-plugin` | Passes |
| `SKILL.md` without markers, against `origin/main`'s | No difference (it has none yet) |
| `sh scripts/docs/check-links.sh` | Passes |
| `openspec validate add-codex-answers-and-waking --strict` | Passes |

The three failures are the ones [`serve-several-agent-hosts`](../archive/2026-12-31-serve-several-agent-hosts/design.md#baseline) recorded: `find_in_page_reveals_a_folded_line` (`code.spec.ts`), `report_with_script_onerror_and_javascript_link_runs_nothing` and `markdown_report_renders_table_in_shadow_root` (`report.spec.ts`). The browser suite ran through an untracked Playwright config that sets only `executablePath`, because the Chromium that this Playwright wants isn't installed here. The full run took a copy of the binary from outside a `debug` folder, so the harness refused 20 tests that open a session. Those 20 and the three were run again with the same binary in `target/debug`: the 20 passed and the three failed again.

## Final Checks

Run 12/31/2026 on a Mac, without the real `codex`. Everything in 8.1 ran on `78627cf6`, after the fixes from the review of the whole branch. All of it but the browser tests (`e2e`) ran again on `3f217ac1`, with the same results. Between the two, no program code changed, only comments, tests, docs, specs and the text of the Codex skill. Only this change's specs, this file and `tasks.md` changed after it, until the merge of `main`.

After `main` was merged with the column (1/1/2027), these ran on `ef3456e4`: `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace` (1277 passed, 0 failed, 3 ignored), `openspec validate --all --strict` (21 passed) and the link check. Archiving this change in a throwaway copy applied cleanly, and all 21 items were valid afterwards. The merge changed `pnpm-lock.yaml`, so the web checks ran again on `b2aab9ff`: typecheck, build and 701 unit tests pass, and `e2e` gives 718 passed and the same 3 failures as `main`.

| Command | Result |
|---|---|
| `cargo fmt --check` | Passes |
| `cargo clippy --all-targets -- -D warnings` | Passes |
| `cargo test` | 1277 passed, 0 failed, 3 ignored |
| `pnpm --dir web typecheck`, `build`, `test`, then `cargo build` | Pass; 701 unit tests in 92 files. The build goes first, as in the baseline |
| `pnpm --dir web e2e` on the installed Chromium build 1243, no download | 718 passed, 3 failed, all three also failing on `main` (below) |
| `git diff --exit-code origin/main -- plugin/hooks plugin/.claude-plugin plugin/skills/agent-office/examples macos .claude-plugin` | Passes |
| `SKILL.md` without markers, against `origin/main`'s | No difference |
| `sh scripts/docs/check-links.sh` | Passes |
| `openspec validate add-codex-answers-and-waking --strict` | Passes |

Three browser tests fail every time: `find_in_page_reveals_a_folded_line` (`code.spec.ts`), `report_with_script_onerror_and_javascript_link_runs_nothing` and `markdown_report_renders_table_in_shadow_root` (`report.spec.ts`). By name, they are exactly the three in the [baseline](#baseline), which ran on `main` at `3bb0f90b`. They failed again on `main` at `cc8a95dc`, where this branch starts. A fourth, `set_aside_resend_survives_a_reload` (`answer.spec.ts`), passed this time and fails now and then, always waiting for the resent answer to show in the list. Repeated 120 times, it failed 12 times here and 15 times on `main` at `cc8a95dc`, at the same line, so this change didn't cause it. Nobody has looked into whether the test or the app is at fault. The Chromium that Playwright wants isn't installed here, so the suite ran through the baseline's kind of config, with the binary in `target/debug`.

`sh scripts/release/test.sh` passes too. The tests in `wake.rs` also ran 20 times in a row, 28 passed each time.

**Ten minutes with a closed session (8.2).** The built debug service, a scratch home and the fake `codex`, with one Codex session that had an answer held and a free lock. A second service with an empty home ran beside it.

| Service | Programs Run | CPU Time at the Start | After 10 Minutes | Used |
|---|---|---|---|---|
| With the held answer | 0 | 0.03 s | 0.14 s | 0.11 s |
| Empty | 0 | 0.02 s | 0.09 s | 0.07 s |

It logged `closed` once a minute. To show that the setup could wake at all, the lock was then taken, and the same service woke the session 3.3 s later.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1, plan, 12/31/2026 | A fresh reviewer | M1: a page published from a fork may belong to the original chat. M2: a session could be out of reach for good while its page said "Idle". M3: the frozen hooks plugin had no `Interrupt`. M4: `take` could mark an answer taken that Codex cut short. Minor: a leaked Claude Code variable; `hooks_not_heard` too sure of itself; a test in the wrong file; missing docs | M1: tested; a fork has its own id everywhere, so the order stands (D2). M2: one stuck rule from stored times (D14), in place of a note in memory. M3: `Interrupt` added (D16), and a reason for each event left out (D17). M4: a limit in `take` itself, beside the skill's advice (D18). Minor: `--host codex` always; softer words once hooks have been heard; the file corrected; `docs/development.md`, `AGENTS.md` and release notes added |
| 2, test results, 12/31/2026 | The spike's second round, on 0.180.0 with a fake model | A killed `codex queue` could count as sent when nothing was; the 20,000-byte limit was a guess | Command limit 20 s; `take` limit 9,000 bytes, argued in D18; D2, D3 and D17 rest on tests; compaction and `Interrupt` left Assumptions |
| 3, confirmation, 12/31/2026 | The round 1 reviewer | None. "No further material findings". Minor: a working helper can hide a stuck answer for longer; an interrupted session read "Idle" for 2 minutes though no wake would come; a locked queue takes longer to show than D14 said | An interrupted session reads "not listening" at once; D14 names the two longer cases |
| 4, architecture, 12/31/2026 | The owner asked whether the shape leans too much on Claude Code. Two independent evaluations, a design from scratch and an audit of the code, neither of which saw this plan | The foundation is neutral. Waking was written as one host's normal case and another's exception; "listening" meant "a wait is connected"; consent to reopen could have spread to Codex | "Nudge" is now "wake" in every name; one loop for any host (D19); reachability asked of the host in one place (D20); consent stays with the host it was given for; D21 to D23 record what was weighed and left out |
| 5, architecture confirmation, 12/31/2026 | Two reviews of the round 4 revision | Neither found the design still leaning on Claude Code in a way that holds Codex back. D19 left out two things a later direct push needs. The shared wake requirement held Codex's own rules on ids and `CODEX_HOME`, which another host would have inherited | D19 and D6 name both; those rules moved to `codex-plugin`, "Codex's Wake Command" |
| 6, the owner's comments, 12/31/2026 | The owner, on the plan page | Why refuse with both apps' ids present, when the hooks could carry which one is inside? | D3 replaced: hooks record it, the service answers, `--host` overrides, and it refuses only when it can't tell. The question to the owner about sessions started inside one another is gone |
| 7, review and test, 12/31/2026 | A review of round 6, and the coordinator's test of both directions with a fake model (`codex-cli 0.180.0`) | None. Both directions pass. In a Codex hook the variable `CODEX_SESSION_ID` can be another session's. Minor: D3's one gap had more causes than it named; a `null` field would have broken Claude Code's hooks during an update | D3 names the causes and what repairs them; the field is left out, never null; a Codex hook's id comes from stdin only; 3.1 is a regression check |
| 8, confirmation, 12/31/2026 | The same reviewer | None. "No further material findings". Minor: the test planted the other app's id and didn't run one app inside the other, and the text claimed more | Reworded here and in `serve-several-agent-hosts`; 3.1 tests real nesting |
| 9, the owner's approval, 12/31/2026 | The owner, on the plan page | The plan is approved: `serve-several-agent-hosts` is released by itself, waking is always on, and the full skill comes first, in place of a Codex section on top | D12 rewritten around one marked source, with Codex's text in outline in Group 4; D13 is the owner's; D15 counts the version per host; roadmap step 5 is folded in here. A trial on the real file, with and without the open branch's edits: taking the markers out gives the file back byte for byte. Not reviewed yet |
| 10, review of round 9, 12/31/2026 | A reviewer of the skill replan | M1: Codex may not read the whole skill, because it cuts a long output in the middle. Minor: `rewrite-end` held a shared rule; only a docs line caught an edit to one side; the word search missed likely slips; `idle` didn't say that a wake approves nothing; `take` to a file clashed with "until it prints nothing"; a test stood one task too early | M1: `reload` says to read the file in parts of 8,000 bytes, a test checks that it stands near the top, and 8.3 asks for a rule from the middle. `rewrite-end` is now three small parts and the rule is shared; each of Codex's parts records its source's hash; seven phrases added to the search, none of them in the shared text with or without the open branch; `idle` says both; the test moved to 4.3. The trial was repeated with the new parts: byte for byte the same, and no conflict |
| 11, group 1's review, 12/31/2026 | A reviewer of the code of groups 0 and 1 | None. "No further material findings", and the interfaces under Group 1 accepted as built. Minor: two mistakes made on purpose passed every test; D3 and the cli spec listed `answer`, which takes no session | 2.3 names two tests for them. `answer` moved to the commands that take no session, and out of "Two Hosts Present": a correction, not a new decision |
| 12, group 4's review, 12/31/2026 | A reviewer of the plugins and the skill | M1: Codex's `idle` text could be read as "record the answers and stop", so work that waited for them would never go on, and nothing would wake the agent again. Minor: a prerelease could ship a changed hooks plugin untested; OpenAI's guide now wants a manifest at the plugin's root; "your scratch folder" means nothing in Codex; no test for a plugin write that fails half-way | `idle` says that waiting work is part of acting on the answers. The release job runs `codex_plugin.rs` before it builds. Both manifests ship, tried on 0.180.0. New part `board-file`. The test is there |
| 13, the fixes and the merge, 12/31/2026 | The reviewer of round 12 | None. "No further material findings"; all five fixes confirmed, and the merge is sound. Minor: D11 froze the hooks plugin at the merge; 8.3 let a hook that is listed but never runs pass; two manifests read as two safety nets; `hooks_not_heard` blames only a missing approval | D11, the note on both manifests and 8.3 say so now. 7.4 has the words for `hooks_not_heard` |
| 14, the owner's decision, 12/31/2026 | The owner | Keep Questions on Pages works in Codex too, from the start | D24, D17 and task 4.6 |
| 15, the question check and group 5, 12/31/2026 | A reviewer of both parts | None. "No further material findings". Minor: the rule that compared times left an answer held and never due after a failed claim or a takeover, and changed answers' times; a signal dated just ahead of the clock skipped the settle time; the guide and flows said nothing is refused in an unattended session, which is true only of Claude Code; nobody has seen Plan mode publish | A mark on each answer (D8; its column has since gone to `main` by itself); settling compares the distance; both docs limited; Plan mode in 8.3 |
| 16, group 6's review, 12/31/2026 | A reviewer of the wake loop | None. "No further material findings", with four minor ones | Fixed in `0bafc24a` |
| 17, group 7's review, 12/31/2026 | A reviewer of reachability and the docs | M1: the docs told the owner of a sandboxed session to allow `agent-office` with a command rule, which covers plain commands only, so publishing would stay blocked. Minor: reopening a chat announces nothing; removing the hooks plugin doesn't stop the wakes of a chat already heard from; two rules for announcing a closed session had no test | M1: network access for workspace-write, which the spike tried, and two lines in 8.3 for what it didn't. D14 and the guide name the reopened chat. D13 corrected. `each_closing_is_announced_once` and `missing_lock_folder_sends_listening_changed` |
| 18, the whole branch, 12/31/2026 | Six reviewers and a verifier, at `6f67a402` | M1: a wake ran the first `codex` on the `PATH` a signal reported, and passed a custom records folder on as `CODEX_HOME`. A sandboxed agent that can reach the socket could so run its own program outside its sandbox; the verifier did it. Minor: the sandbox advice didn't say what network access opens; a helper's signals can delay or repeat a wake; five lines in the docs were out of date; a tool's late `PostToolUse` after an interrupt is untested | M1: three fixed folders, a fixed `PATH`, no `CODEX_HOME`, and no wake for a records folder other than `~/.codex` (D10, task 6.4). Both attacks are tests now; both planted programs ran before the fix and neither does after it. Claude Code's reopen has the same gap behind its two keys, and is a known gap for a change of its own. The advice says it; D6 and the binding page name the helper's costs; 8.3 watches for the late signal. Confirmed in round 19 |
| 19, the fixes of round 18, 12/31/2026 | Two fresh reviewers, at `be1a405a` | None. "No further material findings" from both. Minor: a relative folder, a missing home and two reasons for holding a wake back could break with every test passing; "Listening Events" in force ruled out the events of the wake loop; five descriptions of those events were too narrow; `command -v codex` can show a folder no wake searches; the decision record, the release notes and the skill left out sessions that are never woken | The tests catch each of these now, and each was seen to fail first. "Listening Events" is changed here. A search of the specs in force found six more requirements that this change made untrue, each with a delta now: "Wait Command", "Lifecycle Signals Are Checked", "Session Identity From Claude Code", "Plugin Files", "Idle Footprint" and "Release Workflow". The texts are corrected |
| 20, the owner's decision on the column, 1/1/2027 | The owner | The column goes into 0.4.0 by itself, and Codex into the version after it, so that a Codex version that doesn't start can be put back by itself | `main` merged with its migration file; the spec delta, the release notes, the way back, the proposal and the roadmap follow (task 7.6) |
| 21, the rework of round 20, 1/1/2027 | The reviewer of round 19's fixes, at `b2aab9ff` | None. "No further material findings". Minor: nothing said that this merges only after 0.4.0 is released; the 0.5.0 notes left out prereleases with an older database, and told people who skip 0.4.0 that their tabs and sessions need nothing; the web checks were older than the merge | The order is here, in the roadmap and in the pull request. The notes cover both. The web and browser checks ran again on the merged branch |
