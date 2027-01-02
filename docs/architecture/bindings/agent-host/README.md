# Agent Host

The Agent Host is the program that runs Agent Sessions (see [Roles](../../concepts.md#roles)). This component contract lists what any agent host must provide for Agent Office to work with it, what its binding page must say, and where its code goes. It names no product; the [binding pages](#bindings) do.

## Several Hosts at Once

One Office Service can serve several agent hosts side by side. Each has an id: 1 to 32 characters of `a-z`, `0-9` and `-`, starting with a letter. Every Lifecycle Signal and every publish carries the id of the session's host, and the Office Service stores it with the session. From then on it asks that host's binding, and no other, about the session: how to label it, how to open it, whether it is open, and how to resume it.

- **Once stored, an id doesn't change its meaning.** Pick it once. Renaming it would leave the host's stored sessions with a host nobody knows.
- **A signal without an id** belongs to the first host Agent Office served, because its integration sends none. A new host always sends its own.
- **A signal decides.** The host that sends a session's signals knows itself for certain, so a signal replaces the stored id. A publish sets it only until the first signal.
- **An unknown host is never guessed at.** If the running build has no binding for the stored id, the session's pages and answers still work, but it is never resumed or opened, and it is labelled by its folder alone.

A host isn't chosen by a setting. All the hosts built into the binary are served, and one that fails to install or update doesn't stop the others.

## What It Must Provide

Each item is **Required** or **Optional**. Without a Required item, the core loop (an Agent publishes, the owner answers, the Agent receives the answer) can't work at all, or a [rule that holds everywhere](../../concepts.md#rules-that-hold-everywhere) would break. Without an Optional item the loop still works, and the item says which feature is lost.

Each item ends with **The binding says**: the questions a new host's page must answer. "Not known" is a fair answer until someone has tested it; a guess isn't.

### Session Identity (Required)

A stable id for each Agent Session that the Agent, the Host Integration and the Agent Client can all read. Pages and held answers belong to it, so nothing can be published or taken without it.

- It must be safe to pass as a single program argument and must not read as an option, since a **Headless Resume** names it. The Office Service accepts 1 to 128 characters of `A-Z`, `a-z`, `0-9`, `_` and `-`, not starting with `-`. A host whose ids don't fit needs that rule widened.
- It must stay the same across a resume and a compaction. Where the host starts a new id (a cleared conversation), answers held for the old id stay held under it.
- The host must say which folder the session works in.
- A helper agent and a fork must resolve to an id that the Host Integration also reports. Otherwise a page published from one belongs to a session the Office Service never hears from, and its answers reach nobody.

**The binding says:** where the id comes from, for a command the Agent runs and for the integration; which id a helper agent and a fork get; and whether the integration, or the Agent Client, can see an id that another host left in the environment, as happens when one host's session starts another host.

### Command Access (Required)

A way for the Agent to run the Agent Client as a command from inside its session, with the session id at hand, and to read its output and exit status. Publishing, waiting and taking answers are all Agent Client commands, so without it the Agent can't reach the Office Service.

The Agent may not see all of a long output. The Agent Client must not mark an answer taken that the Agent can't have seen. If the host drops what is over its limit, the Agent Client has to hand over less at a time in that host. If the host keeps the rest where the Agent can read it, nothing is lost.

**The binding says:** which of the host's tools runs the command; whether a command needs the owner's approval; whether it can reach the Agent Channel from where the host runs it; how much of its output the Agent sees; and what happens to the rest.

### Agent Instructions (Required)

A way to give every Agent standing instructions: the page types and their data, how to publish, wait, take answers and report results, and what not to do when reopened unattended. The Agent only runs the Agent Client because it is told how, so without them nothing is published or taken.

An Agent may go on using instructions it read before an update. So the Host Integration names the installed version whenever it hands over answers or a session starts again, and the Agent reads them again if its own differ.

**The binding says:** what form the instructions take, and when a session picks up a new version.

### Lifecycle Signals (Optional)

A way to run the Agent Client at session start (saying whether the session is new, resumed, cleared or compacted), when the owner submits a prompt, after each tool step, and when a turn stops.

- Each signal must carry the session id, its folder and the program search path the session runs with.
- Each must also say whether it comes from the session's main Agent or from a helper agent it started, because only the main Agent may receive answers.

The Session Registry needs the signals to know whether a turn is running and when the session was last heard from. The Reopen Policy resumes only sessions it has heard from, with the same search path.

A turn the owner interrupts may end without a signal. The Office Service then goes on reading the turn as running until it goes stale, 30 minutes after the last signal, and a session that looks busy isn't treated as idle.

**Without them:** no **In-Turn Delivery** (it rides on these signals) and no unattended reopen. Answers still arrive through a **Wake** or when the Agent takes them.

**The binding says:** which of the host's events send each signal; how a helper agent's signal is told apart; whether an interrupted turn ends with a signal; and whether anything tells the end of a session.

### In-Turn Delivery (Optional)

At session start, at a prompt, after a tool step, or at a turn's stop, a way for the Host Integration to add text the Agent reads in this turn. This is how held answers reach a running turn, by claim, write, then ack ([Contracts](../../concepts.md#agent-host-to-office-service)).

- The text needs a known size limit, and the integration keeps its own budget below it.
- At a turn's stop it must be able to keep the turn going with a reason the Agent reads, and to say whether the turn has already been kept going once, so it never loops.
- The host must give the integration a time limit it can stay inside, and must not fail the turn if the integration errs.

**Without it:** no answers during a running turn. They arrive only through a **Wake** or when the Agent takes them.

**The binding says:** the host's size and time limits, the budgets kept below them, and at which of the four moments text can be added.

### Question Check (Optional)

A way for the Host Integration to see a tool call before it runs, and to refuse it with a reason the Agent reads. While the owner has Keep Questions on Pages on, it refuses the host's own tools for asking the owner something, so the question goes on a page ([Contracts](../../concepts.md#agent-host-to-office-service)).

- Where one tool both asks and reports, the integration must see enough of the call to tell which it is. A report goes through.
- It only ever refuses. For any other call it says nothing, so the host's own permission rules still decide.
- It reads the setting for each question. If it can't, the tool runs, so the Agent always has a way to ask.
- A helper agent's question is refused too. In a session the **Attended Signal** says nobody attends, nothing is refused; a host without that signal refuses there too.
- No refusal reaches a question typed as ordinary text. So while the setting is on, the integration also says at session start that questions go on pages, where the host lets it add text then (**In-Turn Delivery**).

**Without it:** Keep Questions on Pages refuses nothing in that host, and the Agent may still ask through the host's own tools.

**The binding says:** which of the host's tools can ask the owner something; how each is recognised, and what happens if the host renames it; whether a refusal holds in every permission mode; and which questions still get through.

### Wake (Optional)

A way for an outside event to start a new turn in an Agent Session that is open but idle, with nobody typing. Waking must not claim answers itself, so it can never race **In-Turn Delivery**.

**Without it:** no wake while idle, and answers wait for the owner's next prompt.

There are two ways to meet it. A host needs one of them. Neither is a fallback for the other; which one fits depends on what the host can do.

| | By the Service | By the Agent |
|---|---|---|
| What the host needs | A command, run from outside the session, that starts a turn in it | To start a turn when a command the Agent left running in the background ends |
| Who acts | The Office Service runs the command once answers are held | The Agent keeps a wait running, which exits once answers are held |
| Also needs | The **Liveness Check** | An **Attended Signal** and, to recover a lost wait, **Session Messaging** |
| Can be reached now when | The Liveness Check says the session is open | A wait is connected |
| Main weakness | A push to a closed session may look like success | A wait dies with its session, and the Agent has to be reminded to start it again |

Today one host is woken each way. For a host woken by the service, the Office Service decides when to run the command, and the binding only builds it. It sends no second wake for answers that one has already covered, because a wake may cost the owner a turn.

**The binding says:** which way the host is woken; how the office can tell that a session can be reached now; and if it can't be, since when.

Of the next two items, Session Messaging matters only to a host that is woken by the Agent. The Attended Signal matters to the [Question Check](#question-check-optional) too.

#### Attended Signal (Optional)

A way for the Agent Client to tell whether a person is attending the session. In a session nobody attends, a background wait could keep the session running for good. So the Agent Client refuses an endless wait there, the Host Integration gives no reminder to keep one, and the Question Check refuses nothing.

**Without it:** every session reads as attended. One that nobody attends gets reminders it can't use and could be kept running by an endless wait. The Office Service still knows its own unattended runs, so those get no reminders either way. But the Question Check goes by this signal alone, so a question in an unattended session would be refused while the owner keeps questions on pages.

**The binding says:** what the signal is, and how a session without it reads.

#### Session Messaging (Optional)

A way for one Agent Session to start a turn in another that is open, addressed by the reference the host gave it (the one a **Session Link** uses), with text the other Agent reads. The host must also tell the sending Agent which sessions are open, and which of those are archived, working or waiting for the owner, so it messages only the ones that can act. A [Reconnect](../../concepts.md#flows) uses it; the Office Service sends no message itself.

**Without it:** no Reconnect, and the owner restarts each lost wait by opening its session and giving it a prompt.

**The binding says:** what the address is, which sessions have none, and whether the host may hold a message for the owner's approval.

### Liveness Check (Optional)

A way to tell from outside the host whether an Agent Session is open anywhere, and when its record last changed. The host must say where it keeps its own records of the session, since the check reads them. The Office Service stores that place with the session.

Two things rest on it:

- **A reopen** needs the session to be closed. Resuming one that is still open would split its history ([decision 0001](../../../decisions/0001-wake-idle-session.md)).
- **A Wake by the service** needs the session to be open. A push to a closed one may look like success, and the answers would seem delivered.

So there are three replies: open, closed, and can't tell. **Can't tell means don't act**, in both cases: no reopen, and no wake.

**Without it:** no unattended reopen, even if the host has **Headless Resume**, and no Wake by the service.

**The binding says:** what the check reads, whether the host documents it, and what counts as can't tell.

### Headless Resume (Optional)

A way to start a closed Agent Session again by its id, in its folder, with no person attending, taking its input as data rather than typed, and exiting with a status when the turn ends.

- It must be able to pre-approve the Agent Client, so the run uses it without asking, and the run must never stop on a prompt.
- It must accept the session's own search path and record location.
- The Reopen Policy runs it under a time cap, as a group of processes the service can end together, so it can end the run on Stop.
- **Something must limit what the run may do, since nobody watches it.** The binding must state that limit, and the command it builds must enforce it. "The host's standing permissions" isn't a limit, because an owner may have allowed everything there. Neither are the instructions in the run's note: they guard against accidents only.
- The owner's consent must name the hosts it covers. A yes given for one host doesn't cover a host added later.

**Without it:** no unattended reopen.

**The binding says:** the command; what limits the run and what enforces that; what the owner's own settings can add to it; and whether the consent names this host.

### Integration Installer (Optional)

A way to install the Host Integration and the **Agent Instructions** for the owner, and to update both on every upgrade, without the owner editing the host's settings by hand.

- Installing again must be safe, and removing must take away only what Agent Office put there.
- It must say which version of the integration is installed. A self-update replaces only the binary, so the Office Service brings the integration up to its own version when it next starts.
- The binding decides when a start should write the integration. A host whose owner adds it by hand is left alone until then.

A host may refuse to run an integration until the owner approves it. If so, an installed integration can sit there and do nothing, which looks like a quiet session. The Office Service may give that approval for the owner only if all three hold: the owner said yes in the Platform's [Consent Prompt](../platform/README.md#what-it-must-provide), the prompt said what will run, and the approval covers only the office's own integration.

**Without it:** the owner installs and updates both by hand, and an upgrade can leave them out of step with the Agent Client.

**The binding says:** what the owner does once by hand; whether the host asks the owner to approve the integration; whether an update cancels that approval; how "installed but not running" shows; and whether the office can read the approval, and give it.

### Session Link (Optional)

A reference the host gives an Agent Session, carried on its **Lifecycle Signals**, and a way to turn that reference into an address that brings the session up in the host's own app, with a label for the control that does it. Only some sessions need have one. The Office Service keeps the reference without reading meaning into it, and shows the browser only the label.

**Without it:** the Owner UI offers no way to open a page's session.

**The binding says:** the reference's form, the address, whether the host documents it, and which sessions have none.

## Where a Binding Goes in Code

A binding is one module under [`crates/agent-office/src/host/`](../../../../crates/agent-office/src/host/). The rest of the code reaches it only through [`host/mod.rs`](../../../../crates/agent-office/src/host/mod.rs), by two traits. Each has its own list of built-in hosts, and a test checks that both lists name the same ids.

- **`AgentHost`**, listed in `Hosts::built_in`, is what the service asks.
- **`HostTools`**, listed in `tools`, is what the commands and the installer ask.

| Item | `AgentHost` | `HostTools` |
|---|---|---|
| The host's id | `id` | `id` |
| Session Identity | `label_rule`, `session_vars` | `session_from_env` |
| Command Access | | `take_limit` |
| Lifecycle Signals, In-Turn Delivery, Question Check | | `hook_profile`, `hooks_not_heard` |
| Wake | `woken_by`, `wake_command`, `unreachable_since` | `wait_refusal` |
| Attended Signal | | `wait_refusal`, and `unattended` in the hook profile |
| Session Messaging | | `message_address`, `reconnect_message` |
| Liveness Check | `liveness`, `quiet_age_ms` | `records_dir` |
| Headless Resume | `can_resume`, `find_program`, `resume_command`, `is_resume_command`, `delivery_text` | `can_resume` |
| Integration Installer | | `integration_version`, `needs_write`, `write_integration`, `refresh_integration`, `remove_integration_leftovers` |
| Session Link | `session_link`, `open_label_rule` | |

Every method has to be written, but an optional item can answer that the host doesn't have it: no program to resume with, a liveness check that can't tell, no link, no address, nothing to install.

Lifecycle Signals, In-Turn Delivery and the Question Check share one piece of code, [`hooks.rs`](../../../../crates/agent-office/src/host/hooks.rs). The Host Integration runs `agent-office hook --host <id> <event>`, which sends `POST /signals` with the host's id, then claims, writes and acks ([agent-socket-api](../../../../openspec/specs/agent-socket-api/spec.md)); for the Question Check it reads `GET /settings` and sends no signal. The binding gives that code a `Profile`: the events it takes, where the session id comes from, the size limits, the texts and the tools that ask. Agent Instructions are files that the installer writes, made from one text for all hosts ([`skill.rs`](../../../../crates/agent-office/src/host/skill.rs)).

**What still leans on the first host.** The help text of `hook` is its own. The [first binding's page](claude-code.md#where-the-binding-reaches-into-core) lists every such place.

A [test](../../../../crates/agent-office/tests/seam.rs) fails when code outside `host/` names a host. Add the new host's name to it.

## Adding a Host

1. Try each item above in the real host, and write its page in this folder from what you saw: one row per capability, in this page's order, with an answer to every **The binding says**.
2. If a Required item is missing, stop: the core loop can't work there.
3. Add the module, its entry in both lists, and its name in the seam test.
4. Add the page to the list below.

## Bindings

Each page says how its host meets each capability above, where in the code, and how clean the boundary is.

- [Claude Code](claude-code.md), woken by the agent: a wait it keeps running.
- [Codex](codex.md), woken by the service.
