# Flows

This page covers the [flows](concepts.md#flows) in today's build: publish, the owner's answer, and the three ways an answer reaches the Agent Session (In-Turn Delivery, Wake, and an unattended reopen by the Reopen Policy through Headless Resume); then the Question Check, getting a lost wait back with a Reconnect, replies and threads, the answer lifecycle in the Answer Ledger, live state, delete, opening a session, pairing and the status menu, install with the Integration Installer, self-update with its start guard, and Release Packaging. The roles, contracts and rules are in [concepts](concepts.md), and what each component must provide is in the [agent-host](bindings/agent-host/README.md) and [platform](bindings/platform/README.md) component contracts. The rest of the page is as built, on today's bindings.

## Publish, Answer, Delivery

An answer reaches the Agent Session in one of three ways: In-Turn Delivery while a turn runs, a Wake while the session is open but idle, or an unattended reopen while it is closed (below). Each path is claim, write, then ack ([rules](concepts.md#rules-that-hold-everywhere), [flows](concepts.md#flows)).

This shows the two ways an answer reaches an open session, as Claude Code does it. In Codex no wait runs: the service starts the turn, and the hook delivers in it ([below](#the-wake-by-the-service)). The third way, for a closed session, is under Unattended Reopen.

```mermaid
sequenceDiagram
  participant A as Agent
  participant C as agent-office CLI
  participant S as Service
  participant B as Browser
  participant H as Plugin hook
  A->>C: publish --id --type --data
  C->>S: POST /pages on the socket
  S-->>B: page_changed over SSE
  B->>S: GET /api/pages/id
  A->>C: wait, in the background
  C->>S: GET /events?session=id
  Note over B: The owner answers
  B->>S: POST /api/pages/id/answers
  S-->>C: answer_changed, held
  alt A background wait is running
    C->>S: GET /answers/held
    C-->>A: wait exits with the held count
    A->>C: take
    C->>S: POST /answers/claim
    C-->>A: one JSON line per answer
    C->>S: POST /answers/ack
  else A turn is running, or the owner types the next prompt
    H->>S: claim, then ack after writing context
  end
  S-->>B: answer_changed, taken
  A->>C: state --patch with status and result
```

Step by step:

1. **Publish.** `agent-office publish` sends the id, type, title, data, optional starting state, the session (`--session`, or the variable its app sets), its agent host, the current folder and the records folder (`records_dir`) to `POST /pages` ([cli/publish.rs](../../crates/agent-office/src/cli/publish.rs)). `Store::publish` checks the page's shape first, and that every recommended option, and no other, says why (`missing_why`, `stray_why`), and that the buttons of each ask and draft are clear (`unclear_choice`). Only a publish checks these: a version stored before those rules is still answered and commented on. Then, in one transaction, it refuses the publish if the data names an image the store doesn't hold (`invalid_data` at that `asset`), refuses a change of type it doesn't allow (`type_change_refused`), creates the page or its next version, records which images that version uses, prunes versions beyond 10 with the images only they used, refuses it if the images its kept versions use come to more than 16 MiB (`too_large: page_assets`), clears a question page's or report's `status`, `result`, `closed` and `rewriting` (or, if the version has another type, all of the page's state), records the session, and queues `page_changed` ([pages.rs](../../crates/ao-core/src/pages.rs)). A refusal writes nothing. Publishing an id another session owns takes the page over, with its held answers, unless that session has an open run. The CLI prints the version, the session the page was taken over from and the type it changed from, if any, and the page's link from `service.json`, never a pairing code.
2. **Notify.** The notifier task hears the event, waits 500 ms for more, reads Waiting on You, and posts one notification per page that wasn't waiting before (`spawn_notifier` in [notify.rs](../../crates/agent-office/src/service/notify.rs)).
3. **Show.** The browser's live views re-read on the event ([live.ts](../../web/src/live.ts)), and the status menu, which follows the same stream, reads the page list again and updates its waiting count and its list of the newest waiting pages ([Pairing and the Status Menu](#pairing-and-the-status-menu)). The same holds on every later step: the menu's count changes on the same `page_changed`, `answer_changed` and `page_deleted` events that move the browser's Waiting on You. The owner's choices are staged in local storage until one Submit sends them together ([staged.ts](../../web/src/answer/staged.ts)); staged work carries over to a new version of the same type where the same item still exists, unchanged ([carry.ts](../../web/src/answer/carry.ts)), and never to one of another type ([below](#when-a-page-changes-type)).
4. **Answer.** The outbox posts `{version, kind, client_id, data}`, with `anchor` on a comment (see [Comments](#comments)), to `POST /api/pages/{id}/answers` and retries network errors and 5xx with the same client id ([outbox.ts](../../web/src/answer/outbox.ts)). `Store::submit_answer` checks, in order: the client id (a resend returns the same answer), size limits, the version (an `answer` must be for the current version, so a stale one is refused with `stale_version`), for an `answer` that the page isn't being rewritten (`page_rewriting`), and the shape, with, for a message naming `thread` (a reply-back), that thread: a person-made comment on the same page, or a person-made message there that names no thread itself and has at least one reply ([replies.rs](../../crates/ao-core/src/replies.rs)). It stamps the time, records `on_requested`, stores it as `held` and queues `answer_changed` ([answers.rs](../../crates/ao-core/src/answers.rs)). Only the browser route makes person-made answers; `agent-office answer` on the socket never does ([browser_api.rs](../../crates/agent-office/src/service/browser_api.rs)).
5. **Wake.** When the session is open but idle, either a running wait hears that one of its session's answers became held and exits, and the Agent Host wakes the Agent; or the service runs the host's command, which starts a turn. Neither claims, so neither can race In-Turn Delivery. If nothing would bring the idle session the answer, it stays held, and once that has been so for 10 s the owner sees the session as not listening, with a yellow warning on that page's header, row and card until the answer is delivered or the session listens or works again ([guide](../guide.md#the-page-list-and-page-controls)). Today's bindings are below.
6. **Take.** Every delivery, by `take` or by In-Turn Delivery, is claim, write, ack: a crash between the write and the ack delivers the answer again once its lease ends, so it is never lost. `agent-office take` claims up to its limit, prints one JSON line per answer, flushes, then acks. If the write fails the claims are released; while a write is blocked they are renewed every 10 s (`claim_write_ack` in [take.rs](../../crates/agent-office/src/cli/take.rs)).
7. **In-turn delivery.** While a turn runs, the Host Integration delivers held answers at each Lifecycle Signal by the same claim, write, ack, and only to the session's main Agent. Today's bindings are below.
8. **Reply.** The agent sets `status` when it starts and `result` plus `closed: true` when done, with `agent-office state` (see Live State Patch). A closed page leaves Waiting on You. When the page isn't good to answer as it stands (the owner's words undid it, or the next version is being made or reviewed), it sets `rewriting: true` with its reason in `status` instead: the page leaves Waiting on You and takes no Submit until the next version clears it. To answer a person's message or comment in place, it replies in that thread (see [Replies](#replies)).

### When a Page Changes Type

An options, decisions, plan, draft, report or blocks page can become any other of these with its next version, under the same id. `check_type_change` in [pages.rs](../../crates/ao-core/src/pages.rs) refuses the rest with `type_change_refused` and a sentence that says what to do: any change to or from checks or work, whose rows are live state that a change would erase, and any change by a session that doesn't own the page. A session that means to take a page over publishes it in its own type first.

- **In the store.** Each version and each answer keeps the type it was made on ([storage.md](storage.md#tables)). A comment or message on an earlier version is checked as that version's type, and an answer is read as its own. The new version, the page's type and the emptied state are written in one transaction, so no read pairs one type with another's data.
- **Staged work.** It records its type. When a page read brings another type, `leaveType` in [PageView.vue](../../web/src/views/PageView.vue) takes the old work apart: no pick crosses, the form starts without it and with no pre-fill from an answer of another type, and the text the owner had typed goes to the kept text, listed above the page to copy and never sent ([keptText.ts](../../web/src/answer/keptText.ts), [KeptText.vue](../../web/src/answer/KeptText.vue)). A draft's earlier edits move there too. Labels come from the old version's data, read from `GET /api/pages/{id}/versions/{v}` when the tab doesn't have it. A tab that is still behind can't write over or clear another tab's work on the newer type ([staged.ts](../../web/src/answer/staged.ts)).
- **On screen.** A tab that had the page open says which type it changed from and to, and holds Submit until the owner presses Got It or changes the form. A Submit that the service refuses because the type changed first is reported as that, not as changes to review.
- **Earlier answers.** Each row is drawn by the answer's own type, with names from the version it answered while that is kept, else ids ([AnswerList.vue](../../web/src/answer/AnswerList.vue)).

### Claude Code

**Wake.** A background `agent-office wait` hears that one of its session's answers became held, reads the count from `GET /answers/held`, prints `{"held": n}` and exits; Claude Code then wakes the agent ([cli/wait.rs](../../crates/agent-office/src/cli/wait.rs), [decision 0001](../decisions/0001-wake-idle-session.md)). `wait` never claims, so it can't race the hooks.

**Hooks.** `agent-office hook <event>` reads the hook's stdin and, for every event but `pre-tool-use`, sends the session's lifecycle signal to `POST /signals`: `start`, `prompt`, `step`, or for Stop `stop_delivered` or `stop_idle`, with the folder, `records_dir`, `PATH`, in a desktop session `host_ref` ([Open a Session](#open-a-session)), and inside another agent host's session that session's id as `outer_session` ([A Session's Host](runtime.md#a-sessions-host)). A SessionStart after compaction adds `keep_turn: true`, which records the signal and leaves the turn as it was ([host/hooks.rs](../../crates/agent-office/src/host/hooks.rs), `record_signal` in [sessions.rs](../../crates/ao-core/src/sessions.rs)):

- **SessionStart** reminds the agent to keep a background `wait` when the session owns pages or holds answers, and names the installed skill's version, as a delivery does, so an agent whose conversation holds an older copy loads it again. While Keep Questions on Pages is on, it also says that questions go on pages ([The Question Check](#the-question-check)).
- **UserPromptSubmit** and **PostToolUse** deliver up to 8 held answers as extra context, within 9,000 UTF-16 units, using the same `claim_write_ack`.
- **PreToolUse** delivers nothing. It runs only for the tools that can ask the owner something ([The Question Check](#the-question-check)).
- **Stop** delivers held answers by blocking the stop with them as the reason, adding a line to restart the wait. With nothing held, if the session owns pages and has no wait connected, it blocks once to tell the agent to start one (rechecking after 500 ms). If the turn already continued once for a Stop hook, it lets it end.
- A subagent's other hooks send their signal and deliver nothing; answers go to the main agent.
- Every hook exits 0, even on error, and gives up before writing after 6 s, under the plugin's 10 s timeout. If only SessionStart's settings read runs out of that time, the lines it has are still written.

### Codex

**Hooks.** `agent-office hook --host codex <event>` runs the same code with Codex's own `Profile` ([hook.rs](../../crates/agent-office/src/host/codex/hook.rs)). What differs from Claude Code's:

- The session comes from stdin alone, and no text names the skill's version or asks for a wait.
- A delivery holds up to 12,000 bytes as context and 6,000 as Stop's reason.
- **SessionStart** says how many answers are held, which come with the next message. It adds the line about questions while that setting is on.
- **Stop** delivers held answers and otherwise lets the turn end.
- **Interrupt** sends the signal `interrupt`: the turn is idle at once, and the session isn't woken until the owner's next message.
- A helper agent's hooks leave the turn as it is, because a session that reads busy is never woken.

**Publish.** If the service hasn't heard the session's hooks in this turn, `publish` still succeeds and prints `hooks_not_heard` on stderr, with what to ask the owner (`hooks_not_heard` in [host/mod.rs](../../crates/agent-office/src/host/mod.rs)).

**Take.** Unless its output goes to a file, `take` prints at most 9,000 bytes of whole answers, since Codex cuts the middle out of a long output. The rest stays held (`more_held`, or `answer_too_long` when not even one fits).

### The Wake by the Service

For a host whose sessions the service wakes, today Codex, one task looks for idle sessions with answers waiting ([waker.rs](../../crates/agent-office/src/service/waker.rs), [decision 0003](../decisions/0003-wake-codex-by-queue.md)). It names no host. It looks when an answer becomes held, when a turn ends, at start, and every 30 s while such a session holds an answer.

1. **Who is due.** `wake_candidates` in [sessions.rs](../../crates/ao-core/src/sessions.rs) gives the sessions that have been heard from, whose stored turn is idle and wasn't interrupted, with no open run, and with a held answer no wake has covered (`answers.woken_ms` is NULL).
2. **What holds a wake back.** In this order, with the code that is logged: an update is being installed (`update_hold`); the last wake is less than 2 minutes old and the session hasn't been heard since (`wake_out`); the last signal is less than 3 s old (`settle`); the host refuses or can't build its command (`bad_session_id`; `other_codex_home`, when the session's records folder isn't exactly `~/.codex`; `no_program`); the session isn't open (`closed`, `no_session_records`, `liveness_unknown`). It is looked at again after 30 s, or when it has settled. None of this runs a program.
3. **Note it, then run it.** `begin_wake` checks step 1 again in one transaction, sets the session's `woken_ms` and marks every held answer that has no mark. Only then does the command start: `codex queue --thread <session> --message <fixed text>`, built by [wake.rs](../../crates/agent-office/src/host/codex/wake.rs), in the user's home, in its own process group, with no input and its output thrown away. `codex` comes from one of three fixed folders, with a fixed `PATH`, whatever the session reported ([why](security.md#other-guards)).
4. **How it ends.** Exit 0 is done (`woken`). A start that fails or another exit code takes the marks back (`cancel_wake`), and it is tried again 30 s later, three times in all; the third leaves the marks. A command still running after 20 s is killed (`wake_timeout`) and counts as sent, because nobody can tell.
5. **Delivery.** Codex runs the message as the prompt of a new turn. The UserPromptSubmit hook claims and hands over the answers, as at any prompt. If it gave nothing, the message tells the agent to run `take`.

**How many turns it costs.** One wake covers every answer held at that moment, and those that come before its turn begins. An answer the agent leaves lying gets no second wake, except after another session takes its page over. An extra, empty turn can come from a wake that crosses a delivery, and from an error exit that hides a message which was sent after all.

**What the owner sees.** An idle Codex session reads "Idle" while it is open and a wake would work. It reads "Idle, not listening" when it is closed or can't be judged, when its last turn was interrupted, when its hooks were never heard, when its records folder isn't `~/.codex`, and when an answer has been stuck for 2 minutes: still held on an idle turn, that long after the latest of the oldest one's time, the last wake and the last signal (`stuck_since` in [waker.rs](../../crates/agent-office/src/service/waker.rs), `unreachable_since` in [codex/mod.rs](../../crates/agent-office/src/host/codex/mod.rs)). The loop sends `listening_changed` when it holds back a session with a held answer for a reason that doesn't pass by itself, and when an answer gets stuck, so an open page reads again.

### The Question Check

While Keep Questions on Pages is on, the agent apps' own ways to ask the owner something are refused, and the agent is sent to a page ([contract](bindings/agent-host/README.md#question-check-optional)).

1. **Switch.** The status menu's item posts `{on}` to `POST /api/settings/ask-on-pages` on the Owner Channel, with no dialog. A change is stored and sends `ask_on_pages_changed`; asking for the state it is already in does neither (`set_ask_on_pages` in [browser_api.rs](../../crates/agent-office/src/service/browser_api.rs) and [settings.rs](../../crates/ao-core/src/settings.rs)). The browser's Settings shows it read-only ([Settings.vue](../../web/src/views/Settings.vue)).
2. **Match.** Claude Code runs `agent-office hook pre-tool-use` before `AskUserQuestion` and `mcp__ccd_turn__wrap_up`, and before no other tool ([hooks.json](../../plugin/hooks/hooks.json)). Codex runs `agent-office hook --host codex pre-tool-use` before a tool whose name starts with `request_user_input` ([hooks.json](../../codex/hooks-plugin/hooks/hooks.json)).
3. **Judge.** In a Claude Code session nobody attends the hook stops here; Codex's hooks can't tell, so there it goes on, in `codex exec` too. Every `AskUserQuestion` asks. A `wrap_up` asks when it has an `ask` that isn't blank or `actions` that aren't empty; a recap alone, `blocked` or not, doesn't (`refusal`, `turn_box_asks` in [hook.rs](../../crates/agent-office/src/host/claude_code/hook.rs)). In Codex, `request_user_input` and `request_user_input_async` ask, and no other tool does (`refusal` in [hook.rs](../../crates/agent-office/src/host/codex/hook.rs)). A subagent's call is judged the same way.
4. **Refuse, or stay quiet.** For a call that asks, the hook reads `GET /settings` on the socket, within 3 s. If the setting is on, it prints `permissionDecision: deny` with a reason that tells the agent to publish a page and give its link; a subagent is told to hand the question back. If it is off or can't be read, it prints nothing and the app goes on as it would have. It never prints another decision (`keep_on_pages` in [hooks.rs](../../crates/agent-office/src/host/hooks.rs)).

SessionStart reads the same setting last, within 1 s, and adds its line in every attended session with no open run, whether or not it owns pages. If that read fails, only that line is missing.

## Comments

A comment is on something on a page: words you select, or a whole item such as an option or a plan section. Any page type takes one, on any version still kept, and it is checked against the version it names. Requirements: [answers](../../openspec/specs/answers/spec.md). The browser offers both on every page type: the icon at the end of a selection, and the icon each item carries. On a `work` page only the summary takes any, since its rows take none.

**Comment and Ask.** A comment's `data` is `{text}`, and the browser sends nothing else: the skill and a run's note tell the agent to read from its words whether it is a question, answered with nothing changed because of it, or feedback to act on in its own work. With `ask: true` it is an Ask, a question for certain. The browser no longer makes these; the service still takes them, for a tab open since before, and those already made keep their tag, their pill and their place in unattended reopen. `true` is the only value `ask` takes. Neither ever authorises anything consequential, such as an outward write, a delete, a merge or a paid change; only a Submit does. `take` and the hooks deliver `ask` and the anchor as they were sent.

**The anchor** says what the comment is on:

```json
{"item": {"kind": "option", "of": "cache", "id": "disk"}, "part": "cons",
 "start": 0, "end": 14, "quote": "Needs clean-up"}
```

- `item` is the thing, and `part` is which of its texts. `start` and `end` count UTF-16 units in that part's text as the page draws it. They are hints: the service checks only that they run forwards.
- Without `part`, `start` and `end`, the comment is on the whole item and `quote` is its name. All three are there, or none.
- `code`, on a block's `source` or `patch` only, is where the selection starts: `{file?, side?, line, last?}`. Lines count from 1, `last` is a later line the selection ends on, and `side` (`old` or `new`) needs `file`. It is not checked against the code.
- On a report, an anchor without `item` is on the report's body, and is `{start, end, quote}`.
- No field may be `null`, and an unknown field is refused.

| `item` | Page Types | Parts |
|---|---|---|
| `{"kind": "summary"}` | every type, when it has a summary | `summary` |
| `{"kind": "question", "id"}` | options, plan, draft | `title`, `why` |
| `{"kind": "option", "of", "id"}` (`of` is the question, or a blocks page's `choice` or `multi` input) | options, plan, draft, blocks | `name`, `summary`, `why`, `pros`, `cons`, `cost` |
| `{"kind": "ask", "id"}` | decisions | `name`, `change`, `reason`, `ifRejected`, `risk`, `choices` (its named choices: each one's name, effect and reason, in order) |
| `{"kind": "section", "index", "heading"}` | plan | `heading`, `body` |
| `{"kind": "draft", "id"}` | draft | `name`, `why`, `text` |
| `{"kind": "input", "id"}` | blocks | `label`, `help`, `cells` (a `rows` input) |
| `{"kind": "block", "id"}`, or `{"kind": "block", "type", "path"}` for a block without an id: its type, and its position in each group from the top, such as `[2, 0]` | blocks | by type: `body` (text, callout), `caption` and `cells` (table), `source` (code), `patch` (diff), `caption` (image), none (group) |
| `{"kind": "step", "id"}` | checks | `name`, `detail` |
| `{"kind": "result"}` | options, decisions, plan, draft, blocks | `heading`, `text`, `rows` |

A blank text is no part, and an image without a caption is no item. Steps and the result live in state, which changes within a version, so for them the service checks the version's type, the form and the part's name, never whether state holds them now.

The check is `check_anchor` in [shapes.rs](../../crates/ao-core/src/shapes.rs) with `check_item` in [comment_items.rs](../../crates/ao-core/src/comment_items.rs). A refusal is `invalid_data` at the field, such as `anchor.item` or `anchor.part`. The table's cases, accepted and refused, are in [comment_items.json](../../crates/ao-core/tests/fixtures/comment_items.json), which the browser's own list, [items.ts](../../web/src/comment/items.ts), is tested against too.

**On a later version** the browser finds each comment's place again (`placeOfThread` in [anchor.ts](../../web/src/comment/anchor.ts)). It stays on its words where the same item's same part (or the report's body) still has them at the same offsets, or has them exactly once (on an item, within one table cell, list entry or row). A comment on a whole item stays while the item is there; on a whole block without an id, only while the block of its type at its place has the name it quotes. Otherwise it is outdated: listed, with no highlight, and on its item's marker while the item is still there. Nothing stored changes.

## Reconnect a Quiet Session

This is for Claude Code sessions, whose agent keeps a `wait`. A Codex session has none to lose, and is never quiet.

A `wait` stops when the desktop app does, and nothing starts it again until its session next runs. A Reconnect sends such a session a message, which starts a turn. Only the owner asks for one ([concepts](concepts.md#flows)); which sessions are quiet is in the [glossary](concepts.md#glossary). The decisions are in [`add-session-reconnect`](../../openspec/changes/archive/2026-12-23-add-session-reconnect/design.md).

1. **List.** The session the owner asked runs `agent-office quiet-sessions`, which reads `GET /quiet-sessions`. `Store::quiet_candidates` finds the sessions whose pages or answers qualify ([sessions.rs](../../crates/ao-core/src/sessions.rs)). The route then drops each one of a host the service wakes and each one with a connected wait (`lacks_a_wait` in [reach.rs](../../crates/agent-office/src/service/reach.rs)), and counts the waits after the store read, so one that connects in between is left out ([agent_api.rs](../../crates/agent-office/src/service/agent_api.rs)).
2. **Read again.** The command leaves out the session it runs in. If any are left, it reads the list again after 5 s and prints only the sessions in both reads, because a service restart drops every wait for a moment ([cli/quiet.rs](../../crates/agent-office/src/cli/quiet.rs)).
3. **Print.** Each session is one JSON line: `{"id", "label", "turn", "last_hook_ms", "held", "pages", "send_to", "message", "reason"}`. The agent-host binding gives the address (`send_to`) and the text (`message`). When there is no address both are null and `reason` says why: `no_address` (no reference, or one not in the host's form) or `moved_on` (another session with the same reference was heard from later, so the address leads to its conversation). `turn` leaves nobody out, since a turn cut off by a restart reads busy for up to 30 minutes.
4. **Send.** The agent checks each address against the desktop app's own session list and sends the message once to each session that can act on it ([binding](bindings/agent-host/claude-code.md#capabilities)).
5. **Start the wait.** The message starts a turn, and the prompt hook hands over held answers in it, as at any prompt. So the message first tells the agent, whichever session it is, to act on those answers. Then, if the message names its session, the agent starts a wait. If the agent forgets, the Stop hook reminds it. Work that was stopped or cut off earlier isn't picked up again.
6. **Check.** About a minute later the asking agent runs the command again and reports to the owner. What the report says is in the [guide](../guide.md#reconnecting-your-sessions).

Requirements: [session-tracking](../../openspec/specs/session-tracking/spec.md), [agent-socket-api](../../openspec/specs/agent-socket-api/spec.md), [cli](../../openspec/specs/cli/spec.md), [claude-code-plugin](../../openspec/specs/claude-code-plugin/spec.md) and [codex-plugin](../../openspec/specs/codex-plugin/spec.md).

## Replies

An agent answers a person's message or comment, on any page type, in place with a reply, and the owner can reply back. A reply is not an answer: it is never held, claimed or delivered, and it doesn't count toward Waiting on You or a reopen. Requirements: [answers](../../openspec/specs/answers/spec.md), [agent-socket-api](../../openspec/specs/agent-socket-api/spec.md), [browser-ui](../../openspec/specs/browser-ui/spec.md) and [live-updates](../../openspec/specs/live-updates/spec.md); the decisions are in [`add-message-replies`](../../openspec/changes/archive/2026-12-10-add-message-replies/design.md).

- **Reply.** `agent-office reply <page> --to <answer-id> --text <file|-> [--client-id X] [--session S]` reads the text as UTF-8, drops the line breaks at its end, and posts `{session, to, client_id, text}` to `POST /pages/{id}/replies` ([cli/reply.rs](../../crates/agent-office/src/cli/reply.rs)). `Store::reply` checks, in order: the client id (a resend with the same session, target and text returns the same reply; other content is `client_id_reused`), the page and that the session owns it, the text (1 to 4,000 characters, not only white space), and the target: a person's message or comment on the page ([replies.rs](../../crates/ao-core/src/replies.rs)). A reply to a reply-back joins the reply-back's thread. It stores the reply and queues `reply_added`; the CLI prints `{"id", "thread"}`. The log carries the route, page id and reply id, never the text.
- **Reply back.** The owner's reply-back is a `message` whose `data` names the thread (`{text, thread}`), sent and delivered like any message (step 4 above checks the thread). It may name a comment at once, before the agent has replied, whatever the comment's status. A message needs an agent's reply first: until then another message does the same job. An agent's own comment starts no thread, so it takes neither a reply nor a reply-back. The agent sees `thread` in its take or hook line, and replies to the reply-back's own `id` to stay in the thread.
- **Read a thread.** `agent-office thread <page> <answer-id> [--session S]` calls `GET /pages/{id}/threads/{answer}?session=` and prints one JSON line per entry, in thread order: `{"id", "kind", "by_person", "made_ms", "text"}`, plus `to` on a reply, `anchor` on a comment and `ask` (always `true`) on an Ask ([cli/thread.rs](../../crates/agent-office/src/cli/thread.rs)). The answer may be the thread's first entry or a reply-back in it. `Store::read_thread` only reads: no status, no client id, no claim and no event. The log carries the route, page id and entry count.
- **Who listens.** `reply_added` carries ids only. Only an open page view acts on it: it reads its page again, and `GET /api/pages/{id}` lists the page's replies as `replies: [{id, to, thread, text, made_ms}]` in stored order, read in the same store call as the page and its answers, with no client id or session id ([browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), [live.ts](../../web/src/live.ts)). Everything else ignores it, including the page list, `wait`, the notifier and the reopen runner ([runtime.md](runtime.md#live-updates)).
- **Show.** The page view groups answers and replies into threads: each thread's first entry, then its replies and reply-backs in time order, the owner's first on a tie ([threads.ts](../../web/src/answer/threads.ts)). Agent reply text goes through the same Markdown component as summaries, never as HTML ([AnswerList.vue](../../web/src/answer/AnswerList.vue)). A thread's Reply sets the Replying To chip on the message box, whose next message carries `{text, thread}` ([MessageBox.vue](../../web/src/answer/MessageBox.vue)). A reply that arrives out of view raises the reply pill instead of moving the screen: an `IntersectionObserver` over the reply rows decides what is in view, and only Show scrolls to the thread and focuses it. The same pill follows the owner's Asks, from what the page read and the outbox already say: it waits while one awaits the agent, then says it was answered until the answer is in sight in its open card or Show is pressed ([replyNotes.ts](../../web/src/answer/replyNotes.ts), [ReplyPill.vue](../../web/src/answer/ReplyPill.vue), [PageView.vue](../../web/src/views/PageView.vue)).

## Answer Lifecycle

This shows the states an answer moves through and what moves it.

```mermaid
stateDiagram-v2
  [*] --> Held: submit_answer
  Held --> Claimed: claim, 30 s lease
  Claimed --> Claimed: renew
  Claimed --> Taken: ack
  Claimed --> Held: release or lease expired
  Held --> SetAside: Stop
  Claimed --> SetAside: Stop or failure cap
  Held --> [*]: deleted with its page
  Taken --> [*]: deleted with its page
  SetAside --> [*]: deleted with its page
  Taken --> [*]: pruned 7 days after, unless it keeps the page off Waiting on You; comments and thread entries kept until page delete
  SetAside --> [*]: pruned 7 days after; comments and thread entries kept until page delete
```

- **Claim** (`claim`, `claim_in` in [answers.rs](../../crates/ao-core/src/answers.rs)) takes held answers in `seq` order and gives each its own random token. While the session has an open run, only answers eligible for that run are claimed, and none once Stop has landed on it. Opening a run is the one claim with another order ([Unattended Reopen](#unattended-reopen)).
- **Renew, ack and release** work only with the current token; anything else is `lease_lost` (`fenced_one`). Acking a taken answer again with its own token succeeds and changes nothing.
- **Lease expiry** returns claimed answers to held every 5 s, except ones an open run lists (`expire_leases`).
- **Set aside** happens only through Stop or a run's failure cap (`stop_session`, `finish_failed_run` in [runs.rs](../../crates/ao-core/src/runs.rs)). A set-aside answer is kept, never delivered again.
- **Comments and thread entries** are never pruned, whatever their status or age: every comment, whoever made it and replied to or not, a message that an agent's reply names as its thread, and every reply-back message. A comment stays because it can still sit on the page's words, and a reply-back can name it at any time. Replies are never pruned either, so all of them go only when their page is deleted (`prune` in [answers.rs](../../crates/ao-core/src/answers.rs), [storage.md](storage.md#retention)).
- **Delete.** An agent can't delete a page while answers are held or claimed; the owner's delete discards held answers only if the count the confirm step showed still matches, and is refused while any is claimed. Its replies go with it, before its answers (`delete_page` in [pages.rs](../../crates/ao-core/src/pages.rs)).
- The transitions are specified in the [answers spec](../../openspec/specs/answers/spec.md).

## Unattended Reopen

The Reopen Policy resumes a closed Agent Session only when both keys are in place, the Liveness Check says the session is closed and quiet, and no other run is open on it. It claims the answers when it opens the run; a run that ends well acks them, and one that fails or times out releases them ([rules](concepts.md#rules-that-hold-everywhere), [flows](concepts.md#flows)).

This shows how a person's answer reopens a closed session, and the three ways a run ends.

```mermaid
sequenceDiagram
  participant B as Browser
  participant S as Store
  participant R as Reopen runner
  participant F as Claude Code files
  participant K as claude resume run
  B->>S: person-made answer that may start a run
  S-->>R: answer_changed, held
  R->>S: run_candidates
  R->>R: settle 3 s, gap 5 min, free slot, session's host built in, folder, claude found
  R->>F: any live process, transcript quiet 20 s
  R->>S: open_run claims up to 8 answers
  R->>K: spawn with the note and answers on stdin
  loop every 10 s
    R->>S: renew claims
  end
  alt exit 0
    R->>S: ack, close as done
  else exit non-zero or the 15 minute cap
    R->>S: finish_failed_run releases, or sets aside after 3 failures
  else the owner presses Stop
    B->>S: stop_session sets answers aside
    R->>K: SIGTERM, then SIGKILL after 5 s
  end
```

**Two keys.** The agent asks with `publish --request-unattended`, which marks only that version; any later publish without it withdraws the request ([cli/publish.rs](../../crates/agent-office/src/cli/publish.rs), [pages.rs](../../crates/ao-core/src/pages.rs)). The owner turns on one global setting from the status menu's Unattended Reopen item, which posts `{on: true}` to `POST /api/settings/unattended` on the Owner Channel; only a native macOS dialog's Turn On button can turn it on, and the item reads "Confirm on Your Mac…" until the dialog is answered (`set_unattended` in [browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), [dialog.rs](../../crates/agent-office/src/service/dialog.rs), [MenuController.swift](../../macos/notifier/Sources/agent-office-notifier/MenuController.swift)). The browser's Settings shows the setting read-only, "On since" a date or "Off" ([Settings.vue](../../web/src/views/Settings.vue)). Turning it off, from the menu, needs no dialog.

**Eligible answers** (`eligible_sql` in [answers.rs](../../crates/ao-core/src/answers.rs)): the page's current version asked for reopen; the answer was made on that version while it asked; a person made it; it was made after the setting was last turned on, and after the page's last Stop.

**Riding along** (`starts_sql`, `plain_sql` and `waiting_sql` in [answers.rs](../../crates/ao-core/src/answers.rs)). A plain comment is one without `ask`, and a message whose thread is a plain comment counts the same. While their page is Waiting on You, these are eligible but start no run, so comments made while reading don't start one before the Submit. They may start one once the page stops waiting: it is submitted, closed, or being rewritten, when no Submit can come to carry them. An Ask, a message in an Ask's thread, any other message and a Submit may start a run whatever the page waits on. Reports, checks and work pages never wait, so any eligible comment there may start one.

**Candidates** (`run_candidates` in [runs.rs](../../crates/ao-core/src/runs.rs)): the setting is on, the session has sent at least one lifecycle signal, it has no open run, and it holds an eligible answer that isn't only riding along.

**Guards, in order** ([runner.rs](../../crates/agent-office/src/service/runner.rs)). Guards 6 to 8 ask the session's own agent host through `AgentHost`; today's answers come from the Claude Code binding ([resume.rs](../../crates/agent-office/src/host/claude_code/resume.rs), [liveness.rs](../../crates/agent-office/src/host/claude_code/liveness.rs)). The code a guard logs when it holds a run back is in brackets.

1. The newest answer that may start a run is at least 3 s old (`settle`).
2. The session's last run started at least 5 minutes ago (`gap`).
3. Fewer than 2 runs are open (`slots`).
4. The session's agent host is built into this version (`no_host`) and can reopen a session unattended (`no_resume`), which Codex's can't.
5. The recorded folder is a directory (`no_folder`).
6. The host's resume program is found (`no_program`): `claude` on the session's signal-reported `PATH`, then `~/.local/bin`, `/opt/homebrew/bin` and `/usr/local/bin`.
7. No host process holds the session: no Claude Code session file under `<records_dir>/sessions/` names it with a live process (`live`, or `live_unknown_file` for a file of an unknown shape). Resuming a session that is still open forks its transcript ([decision 0001](../decisions/0001-wake-idle-session.md)), so anything unreadable counts as live, and a missing `sessions` folder holds the run back too (`no_session_records`).
8. Its transcript under `<records_dir>/projects/` exists (`no_transcript`) and hasn't changed for 20 s (`quiet`).

Then `open_run` checks the limits again and claims up to 8 answers in the same transaction, listing them on the run ([runs.rs](../../crates/ao-core/src/runs.rs)). It opens nothing unless one of them may start a run. It claims (`claim_for_run`) first the answers that aren't plain, then plain ones that may start a run, then those riding along, each group in `seq` order, so older comments can't crowd out the Submit. The first group present is the run's lead. A guard that holds back sets a recheck: 5 s for timing guards, 30 s for ones that wait on the outside world.

**The run.** `claude --resume <id> --print --permission-mode dontAsk --allowedTools Bash(agent-office:*)`, in the recorded folder, in its own process group, with the signal-reported `PATH`, and with `CLAUDE_CONFIG_DIR` set to the session's `records_dir` unless that is `~/.claude`. It doesn't get the service's own `CLAUDE_CODE_HOST_SESSION_ID`, or another host's session id, which a service started by hand inside a session has. The binding builds the program, arguments and environment (`resume_command` in [resume.rs](../../crates/agent-office/src/host/claude_code/resume.rs)); the runner adds the folder, the process group and stdin. Stdin gets a fixed note (Agent Office reopened this; nobody is watching; do what the answers ask and show the result on the page; answer a comment with `ask` in its thread and change nothing because of it; only a Submit is a yes to anything consequential, and a message or comment never closes a page that waits for one; leave outside writes for the owner, even after a Submit; don't start a wait or delete pages), a cut-off note if the last run was cut off, then the answers in the hooks' delivery format, with their last line saying more are held when the run claimed a full 8 or left some out (`NOTE`, `run_input`). If that text can hold none of the run's lead, the run releases the other answers and ends `failed` without starting `claude`, so only the lead counts the failure. Inside the run the hooks never ask for a wait: Claude Code sets `CLAUDE_CODE_SESSION_ATTENDED=0` in `--print` mode, and the session has an open run (`unattended` in [env.rs](../../crates/agent-office/src/host/claude_code/env.rs), `stop` in [hooks.rs](../../crates/agent-office/src/host/hooks.rs)).

**How it ends** (`finish_step` in [runner.rs](../../crates/agent-office/src/service/runner.rs)): Stop wins, as `stopped`. Then the 15-minute cap, as `timed-out`, whatever the exit code. Exit 0 acks the answers, as `done`, or `ack-lost` if an ack was refused. Any other exit is `failed`. A failed or timed-out run releases its answers, or sets one aside once it has been in 3 such runs. That counts every answer the run was given, plain comments that rode along included; only when none of the lead fits the text are the others released first, with nothing counted. A service restart closes open runs as `service-restarted`, which doesn't count as a failure.

**Stop.** The page's Stop button calls `POST /api/pages/{id}/stop`, which stops the open run of the page's owner session. In one transaction it records the Stop time on the session's pages and the run, and sets aside the run's claimed answers and the held or claimed answers on its pages made up to now; the runner then ends the process group (`stop_session` in [runs.rs](../../crates/ao-core/src/runs.rs), `stop_run` in [runner.rs](../../crates/agent-office/src/service/runner.rs)). Requirements: [unattended-reopen spec](../../openspec/specs/unattended-reopen/spec.md).

## Live State Patch

`agent-office state <id> --patch <file|-> [--if-revision N]` sends a JSON merge patch to `PATCH /pages/{id}/state` ([cli/state.rs](../../crates/agent-office/src/cli/state.rs)). `Store::patch_state` applies it, refuses with `revision_mismatch` if `--if-revision` isn't current, refuses any result that breaks the type's state shape (writing nothing), bumps the revision and queues `page_changed` ([pages.rs](../../crates/ao-core/src/pages.rs)). Browsers re-read the page. A new version of a question page or report clears `status`, `result`, `closed` and `rewriting`, and one of another type empties the state; publishing a `checks` or `work` page never touches its state.

## Delete

- **By an agent:** `agent-office delete <id> [--force]` calls `DELETE /pages/{id}` on the socket ([cli/delete.rs](../../crates/agent-office/src/cli/delete.rs)). Only the owning session may delete; a work page needs `--force`; any held or claimed answer refuses it.
- **By the owner:** `DELETE /api/pages/{id}` with the held count the confirm step showed ([browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), [deletePage.ts](../../web/src/pages/deletePage.ts)). Any page may go, a work page included. Held answers are discarded only if the count still matches; a claimed answer refuses it. Deleted from the page's own header, the page leaves that tab's list at once, before the list is read again ([live.ts](../../web/src/live.ts)); everywhere else it goes with the read the event causes.

Either way `delete_page` removes the page, its versions, state, replies and answers in one transaction, records the id and last version in `deleted_pages`, and sends one `page_deleted` ([pages.rs](../../crates/ao-core/src/pages.rs)).

## Open a Session

The owner can bring up the Agent Session behind a page, where the Agent Host gives it a [Session Link](bindings/agent-host/README.md#what-it-must-provide). Today that is a session in the Claude desktop app's Code tab.

1. **Report.** In a desktop session, each hook sends the app's session id as `host_ref`, and the store keeps the last one it was given, until a signal from another agent host replaces or clears it. A changed reference sends `session_changed`, so an open page shows the control without a reload (`record_signal` in [sessions.rs](../../crates/ao-core/src/sessions.rs)).
2. **Offer.** The owner status in the page list, page and preview replies carries `open_label`, the control's text, or null when the session has no link. The browser draws the control only when there is a label, on the page's made-by line and in each row and card.
3. **Open.** A press posts `{}` to `POST /api/pages/{id}/open-session` ([openSession.ts](../../web/src/agent/openSession.ts)). The service reads the reference of the page's session, asks the binding for the link, and hands it to macOS ([browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), [launcher.rs](../../crates/agent-office/src/launcher.rs)). It stores nothing and sends no event.
4. **Reply.** `{"opened": true}` means macOS took the link; whether the app then found the session can't be told. A session with no link is refused with `no_session_link` (409), and a launch that fails or runs past 30 s with `open_failed` (500). The browser shows "Not opened" with the code, and nothing on success.

What the route can and can't open is in [security.md](security.md#other-guards). Requirements: [Open Session Route](../../openspec/specs/browser-api/spec.md) and [Open the Page's Session](../../openspec/specs/browser-ui/spec.md).

## Pairing and the Status Menu

The Owner UI's two faces pair differently but meet the same guards on the Owner Channel ([pairing](concepts.md#flows), [rule 10](concepts.md#rules-that-hold-everywhere)).

**The browser app.** `agent-office open [--waiting | -- <page-id>]` gets a one-use code from the socket's `POST /pair-codes` and opens the page list, the Waiting on You view or a page with the code in the URL fragment; the UI trades it for the `ao_session` cookie. The steps are in [security.md](security.md#pairing-and-the-session-cookie).

**The status menu** pairs itself, in its own process ([OwnerClient.swift](../../macos/notifier/Sources/AgentOfficeKit/OwnerClient.swift), [SocketClient.swift](../../macos/notifier/Sources/AgentOfficeKit/SocketClient.swift)):

1. It finds its home (`AGENT_OFFICE_HOME`, which its LaunchAgent sets, else the default) and the port in `service.json`.
2. It reads `socket-token` afresh and posts `POST /pair-codes` over the socket with `X-Agent-Office-Token`, one hand-written HTTP/1.1 request; a 401 retries once with a fresh token file, as the CLI does.
3. At once it posts the code to `POST /api/pair` and reads the session token from the reply's `Set-Cookie` itself. The code is never in an argument, a URL, a file or a log, and the token lives only in memory: its URL session keeps no cookies, cache or credentials.
4. Every request then carries `Cookie: ao_session=<token>`, `X-Agent-Office: 1`, and on anything but GET `Origin: http://127.0.0.1:<port>`. A 401 pairs again once; a second drops the token, and only the event stream's reconnect pairs again.
5. After an unreachable service, a timeout or a closed stream, it asks `GET /ping` over the socket and reads `service.json` again before it sends the token anywhere, since while the service is down another local user could listen on the port.

```mermaid
sequenceDiagram
  participant M as Status menu
  participant K as Unix socket
  participant T as Loopback TCP
  participant S as Store
  M->>K: POST /pair-codes with the socket token
  K->>S: store the code's hash
  K-->>M: one-use code, kept in memory
  M->>T: POST /api/pair with the code
  T->>S: spend the code, start a browser session
  T-->>M: Set-Cookie ao_session, kept in memory
  M->>T: GET /api/events
  M->>T: GET /api/pages, /api/settings, /api/updates
  S-->>T: an event after commit
  T-->>M: event over SSE
  M->>T: read all three again, at most every 500 ms
```

**What it reads and does.** It shows the waiting count beside its icon and the 5 newest waiting pages, each title cleaned to plain text and cut at 50 characters ([Titles.swift](../../macos/notifier/Sources/AgentOfficeKit/Titles.swift)); a page item runs `agent-office open -- <page-id>`. Its writes are the browser API's: `POST /api/updates/check`, `POST /api/updates/install`, `POST /api/updates/settings` (`mode` or `channel`), `POST /api/settings/ask-on-pages` and `POST /api/settings/unattended`. Turning on Install Automatically or Unattended Reopen waits up to 75 s for the service's own dialog, showing "Confirm on Your Mac…"; a decline leaves the item as it was. The app adds no confirm of its own and no way past the dialog ([security.md](security.md#other-guards)).

**Check Now stays open.** Choosing a standard item closes the menu, so Check Now is the one item the app draws itself ([CheckNowView.swift](../../macos/notifier/Sources/agent-office-notifier/CheckNowView.swift)). It sends one check at a time and shows the outcome under it. It also asks VoiceOver to announce the outcome, which VoiceOver [doesn't do yet](README.md#known-gaps). Every change edits the open menu in place, by each entry's id ([MenuEdits.swift](../../macos/notifier/Sources/AgentOfficeKit/MenuEdits.swift)), so the highlight stays. A check the service records as failed is in `last_error`; one whose request got no answer is known only to the menu, which shows why until it closes.

**Service state.** While the stream is open the header reads Running. When it drops during an install it reads Restarting for up to 60 s; after Start Service, Starting for up to 15 s. Otherwise it runs `agent-office service status` every 5 s and reads Running · Reconnecting… or Not Running, never `service.lock` itself ([State.swift](../../macos/notifier/Sources/AgentOfficeKit/State.swift)).

**Quit and start.** Quit asks first, runs `agent-office service stop`, and exits 0, so its LaunchAgent leaves it stopped; a failed stop shows the error and the menu stays. Start Service, opening the app, and `agent-office service start` all bootstrap or kickstart the service and kickstart the menu ([runtime.md](runtime.md#the-launchagents)).

**Following a self-update.** After each read of `GET /api/updates` it reads its bundle's `Info.plist` from disk again, and exits 75 only when the version on disk equals the service's and the one it launched with doesn't; launchd then starts the new app ([Relaunch.swift](../../macos/notifier/Sources/AgentOfficeKit/Relaunch.swift)). Requirements: the `status-menu` spec, and "A Native Client Pairs in One Process" in [browser-access](../../openspec/specs/browser-access/spec.md).

## Install and Upgrade

`agent-office service install` runs from the binary inside an app, usually `Agent Office.app/Contents/MacOS/agent-office` unpacked from a release (`install` in [launchd.rs](../../crates/agent-office/src/launchd.rs)):

1. Find the app holding the running binary from its canonical path, so a run through the `~/.local/bin` link finds the installed app. A binary outside an app is refused (exit 1) before anything is written.
2. Unless that app is the installed one, copy it to `~/Applications/.Agent Office.app.<pid>.tmp` and swap it into `~/Applications/Agent Office.app` in one `renamex_np(RENAME_SWAP)` (a plain rename when none is installed), then remove the old copy, now at the temp name, and any temp copies a cut-short install left. A running service or menu keeps its open files.
3. Remove `<home>/updates/previous/`, since a manual install ends any pending update, unless `update-state.json` names this build as `to` with `from_schema` (the CLI's own update path, below). Warn when the app carries `com.apple.quarantine`. Have LaunchServices register the app (`lsregister -f`); a failure only warns.
4. Link `~/.local/bin/agent-office` to the app's `agent-office`, replacing a link to the older layout's binary but leaving anything else there alone; warn if `~/.local/bin` isn't on `PATH`, since the hooks run the bare name.
5. Move the older layout: unregister and remove `<home>/AgentOfficeNotifier.app` and remove `<home>/bin/agent-office` with their temp copies (`remove_legacy`). A failure only warns.
6. Write the embedded plugins to `<home>/claude-plugin/` and `<home>/codex-plugins/`, building each folder beside the old copy and swapping the two in one step (`host::write_all`, which calls `write` in [Claude Code's plugin.rs](../../crates/agent-office/src/host/claude_code/plugin.rs) and [Codex's](../../crates/agent-office/src/host/codex/plugin.rs)).
7. Write the service's plist, boot out any loaded service, wait up to 5 s for it to go, and bootstrap the new one, retrying while launchd is still busy.
8. Do the same for the menu's plist and job; any failure here only warns.
9. Once the service has started, and only if step 6 wrote Claude Code's plugin, run `claude plugin marketplace update agent-office` and `claude plugin update agent-office@agent-office --scope user`; failures only warn (`HostTools::refresh_integration`, which for Claude Code calls `refresh` in [plugin.rs](../../crates/agent-office/src/host/claude_code/plugin.rs)).

An upgrade by hand is the same command from a newer app. The new service applies any pending migrations when it opens the database, writing a `.pre-v<N>` copy first if one rebuilds a table ([storage.md](storage.md)). The owner's steps are in [operations.md](../operations.md#upgrade). Requirements: [service-lifecycle spec](../../openspec/specs/service-lifecycle/spec.md), [claude-code-plugin spec](../../openspec/specs/claude-code-plugin/spec.md).

### Self-Update

The service checks the update feed 2 minutes after it starts, then every 6 hours of awake time (the timer doesn't run while the Mac sleeps), and when asked (`agent-office update --check`, or the browser API's check route). A check downloads `<channel>.json` and its `.minisig` from the `update-feed` release over HTTPS, verifies the signature against the keys built into the binary before reading the manifest, then checks the manifest's fields and records what it found; a 404 means nothing is published on that channel yet. Errors (`fetch_failed`, `bad_signature`, `bad_response`) go in `last_error` and never fail the check's route ([update/check.rs](../../crates/agent-office/src/update/check.rs), [update/manifest.rs](../../crates/agent-office/src/update/manifest.rs)). In `notify` mode a newly found version posts "Update available" once.

An install starts from `agent-office update`, the browser API's install route, or, in `auto` mode, the automatic loop once the quiet-moment gate passes (`auto` mode, a release available and not held back, not a dev build, running as the installed binary, no unattended run open, no person-made answer for 10 minutes; [update/auto.rs](../../crates/agent-office/src/update/auto.rs)). With the service running, every install runs in the service, in a task of its own, so a caller that gives up doesn't stop it ([update/install.rs](../../crates/agent-office/src/update/install.rs)):

1. **Early refusals.** Take `update.lock` without waiting (`update_running`), refuse while an unattended run is open (`run_open`), run a fresh check, and refuse when the manifest's version isn't above the installed binary's (`nothing_to_install`); when that binary reports no version, the service compares with its own. Only then is `installing` set.
2. **Download** the manifest's `url` into `<home>/updates/<version>/`, HTTPS only, within 120 s and at most the manifest's `size` (`download_failed`).
3. **Verify.** The SHA-256 matches the manifest (`checksum_mismatch`); the `tar` listing holds only files and folders under `agent-office-<version>/` with no absolute or `..` path, and the unpacked tree holds no link, no hard link and nothing outside that one folder (`bad_archive`); `codesign --verify --strict` against the pinned requirements for `Agent Office.app/Contents/MacOS/agent-office` and for the app itself (`signature_mismatch`); the new binary's `--version` (`wrong_version`).
4. **Preflight.** Copy the database with `VACUUM INTO` into `<home>/updates/<version>/check/` and run the new binary's `service check` on the copy, which is removed once the check ends. A failure sets the version aside (`preflight_failed`).
5. **Record backup** to `<home>/backups/agent-office-pre-<version>.sqlite`, keeping the newest 3.
6. **Gate and hold.** Hold new unattended runs, then check again that none is open; if one is, let go and stop (`run_open`).
7. **Swap.** Refuse with `swap_failed` unless the service runs as the installed binary and `~/Applications` can be written. Write `update-state.json` with `from_schema` (the store's `user_version` now) and `starts: 0`, then swap the checked app from `<home>/updates/<version>/release/` into `~/Applications/Agent Office.app` in one `renamex_np(RENAME_SWAP)`, so the checked bytes are the installed bytes. When the home is on another volume, the app is first copied to a temp name in `~/Applications` and its signatures checked again there. Register the new app with LaunchServices, and move the app it replaced to `<home>/updates/previous/Agent Office.app` for the start guard (a failure there only warns, and the update goes on with no kept copy, fail-forward). A failed swap removes `update-state.json` and leaves the old app whole (`swap_failed`), and the service keeps running ([update/install.rs](../../crates/agent-office/src/update/install.rs)).
8. **Restart.** Shut down as on a signal and exit 75; launchd starts the new binary from the same path. If the new build serves, it records `installed` or `not_applied` from `update-state.json`, removes the kept app, posts the after-install notice for an automatic install, and brings the plugin up to its own version. If it can't start, the start guard decides (below).
9. **Open tabs.** Each browser tab's stream reopens on the new service, and the tab finds out whether its web app was replaced ([runtime.md](runtime.md#live-updates)). If it was, the tab reloads by itself when nothing can be lost, or shows the update bar until you reload it.

Every install records `last_install` `{from, to, outcome, ms}`, except `update_running` and `nothing_to_install`, which install nothing and leave it as it was, and an automatic install that was refused early or stopped at the gate, which records nothing. An automatic install that ends in `preflight_failed`, `swap_failed` or `not_applied` also sets its version aside, so it isn't retried every 5 minutes; `agent-office update --to <version>` still can. Any install the start guard put back is set aside the same way, asked for or automatic. Any other failure once the download has started, and a stop at the gate under the hold, holds the version back from automatic installs until the next timed check. A `to` that isn't a version is refused with 422 `invalid_data` before any of this. Nothing is rolled back, with one exception, the start guard below; the database is never restored, and the record backups (`backups/` in [runtime.md](runtime.md#files)) stay a record only.

With the service stopped, `agent-office update` does steps 1 to 5 itself, on a home with an installed service only, holding `service.lock` so no service starts under it. Before it opens the database, for an install and for `--check`, it refuses with `nothing_to_install` ("run the installed agent-office") unless it is the installed binary or reports the same version, so another build can't migrate the database under the installed service. Then it boots the service's LaunchAgent out, writes `update-state.json` (with `from_schema` and `starts: 0`), moves the installed app to `<home>/updates/previous/Agent Office.app` (a copy across volumes, or no kept copy if that fails), lets the lock go and runs the release app's own `agent-office service install`, which places the new app with a plain rename and starts it. If that install fails, it boots the job out again, waits for it to unload, puts the kept app back (a swap when the release's install placed a new app, a rename otherwise) and bootstraps the old plist again so the old service comes back ([cli/update.rs](../../crates/agent-office/src/cli/update.rs)). Requirements: the `self-update` spec.

### The Start Guard

A new build that fails before it first serves is put back, as long as the database's schema hasn't moved; otherwise it is reported once and left to restart, fail-forward ([update/guard.rs](../../crates/agent-office/src/update/guard.rs), [runtime.md](runtime.md#startup-order)). It works like a trial key: the old build keeps its own key (the app in `updates/previous/`) until the new one has opened the door once.

```mermaid
flowchart TD
  newbuild["New build starts: lock taken, port bound"] --> armed{"update-state.json names this build,<br/>from_schema set, kept app there?"}
  armed -->|"no"| plain["Start as usual, fail-forward"]
  armed -->|"yes"| count["starts + 1, written"]
  count --> third{"3rd unserved start?"}
  third -->|"yes"| schema1{"user_version = from_schema?"}
  schema1 -->|"yes"| revert["Put the kept app back, exit 75"]
  schema1 -->|"moved, first time"| report1["Record start_failed, post once,<br/>then open the store"]
  schema1 -->|"can't read"| openstore
  third -->|"no"| openstore["Open the store, migrate, record the outcome"]
  report1 --> openstore
  openstore -->|"served"| served["Remove the kept app"]
  openstore -->|"error or panic"| schema2{"user_version = from_schema?"}
  schema2 -->|"yes"| revert
  schema2 -->|"moved"| report2["Record start_failed, post once, exit 1"]
  schema2 -->|"can't read"| later["Exit 1, decide next start"]
  revert --> old["launchd starts the old build:<br/>not_applied, set aside, Update didn't take"]
```

- **Arming.** After the lock and the port bind, before the store opens, the start arms when `update-state.json` names this build as `to` with `from_schema` set, `<home>/updates/previous/Agent Office.app` exists, and the file can be written with `starts` one higher. A file from a build without the guard, no kept copy, or a failed write starts unarmed. A lock clash or a taken port never counts.
- **Counting.** A build that dies without reaching its error handling (an abort, a kill) is caught by the count: on its 3rd unserved start it tries the revert before opening the store. If the revert is refused (the schema moved or can't be read, or `start_failed` is set), it opens the store as usual. If putting the app back fails, it records `start_failed` and exits 1, and the next start opens the store, so a passing fault such as a full disk doesn't become a lasting outage. A SIGTERM or SIGINT before serving (Quit, `service stop`, logout) takes its count back.
- **The revert.** With `start_failed` already set, nothing is put back. Else it reads `user_version` read-only with a 5 s busy timeout; a busy or locked database means "can't tell": exit 1 with nothing recorded. If the schema still equals `from_schema`, it writes `reverted`, swaps the kept app back into `~/Applications` (or renames it there when nothing is installed; across volumes, a temp copy first), registers it, removes the failed app and the kept folder, and exits 75. launchd starts the old build, whose `before_serving` records `not_applied`, sets the version aside, and posts one "Update didn't take" in place of the automatic install's usual notice. If putting it back fails, it clears `reverted`, records `start_failed` (`revert_failed`), posts the notice below and exits 1.
- **Schema moved.** It records `start_failed` with the schema it read, posts one "Update couldn't start" through the notifier (no store needed), marks it posted, and exits 1. launchd keeps restarting the build every 10 s, and later failures exit 1 quietly. A manual install of a working release starts cleanly and clears the file. When `start_failed` is set, the start that finally serves posts no update notice.
- **Outside the guard.** A build killed before its own code runs (a loader or code-signing kill) never counts; the install's `--version` and `service check` on a database copy cover that case before the swap. The guard protects only updates installed by a build that has it.
- **Test hooks.** `AGENT_OFFICE_TEST_FAIL_START` (`before_open`, `after_migrate`, `panic`) makes a test build fail at that point, and `AGENT_OFFICE_TEST_CROSS_VOLUME` makes the CLI's own path copy instead of rename; both are read only under test hooks.

## Release Pipeline

[release.yml](../../.github/workflows/release.yml) runs on a push to `main` that changes more than docs, OpenSpec files or Markdown (anything under `plugin/` counts, and so does `THIRD-PARTY-NOTICES.md`, so a notices refresh after a failed check ships), and on a pushed `vX.Y.Z` tag. It can also be started by hand (`gh workflow run release.yml`), which acts as a push to the ref chosen (without the paths filter); the guard publishes only from `main` or a `vX.Y.Z` tag. One run per ref at a time; a newer `main` push replaces a waiting one.

1. On a tag only, [test.yml](../../.github/workflows/test.yml) runs every test suite on the tagged commit, in one job that holds no secret; nothing below runs unless all pass. It can also be started by hand on any branch. A push to `main` skips it.
2. GitVersion works out the version: a prerelease (`-pre.N`) on `main`, a stable version on a tag. A tag's checkout is on no branch, so the workflow first puts the commit on a local `main`; otherwise GitVersion gives a wrong version once `main` has moved past the tag.
3. [guard.sh](../../scripts/release/guard.sh) decides whether to publish. Among its checks, it fails if a tag doesn't match the version or isn't on `main`, if a draft release is left over, if the version's tag or release belongs to another commit, or if a prerelease that sorts below a stable tag comes from a commit the tag doesn't contain, since the tag's release would put older code on the Macs that run that prerelease; it skips quietly if the release already exists for this commit, or if `main` carries a stable version whose tag run will publish it.
4. Install and build the web UI with pnpm, check that [THIRD-PARTY-NOTICES.md](../../THIRD-PARTY-NOTICES.md) is current ([notices.sh](../../scripts/release/notices.sh) `--check`), run the tests of Codex's plugins and skill ([codex_plugin.rs](../../crates/agent-office/tests/codex_plugin.rs)), which a push to `main` would otherwise skip, then `cargo build --release --locked` with `AGENT_OFFICE_VERSION` set ([build.rs](../../crates/agent-office/build.rs) embeds `web/dist` and fails a release build without it).
5. Import the signing certificate into a temporary keychain and run [build.sh](../../macos/notifier/build.sh): it builds the Swift package and assembles `target/app/Agent Office.app` with the release binary as `Contents/MacOS/agent-office`, signs that binary (identifier `local.agent-office`), then signs the app.
6. Smoke test: the app's layout passes [check-app.sh](../../macos/notifier/check-app.sh), the inner binary's `--version` matches, the inner binary and the app satisfy the pinned requirements in [macos/signing/](../../macos/signing/), and `service check` on a fresh home reports a schema equal to the migration count and integrity `ok`.
7. Pack `agent-office-<version>-aarch64-apple-darwin.tar.gz` (`agent-office-<version>/Agent Office.app`, with `LICENSE` and the notices beside it) with a SHA-256 file, and check the unpacked copy's layout and signatures again and its licence files against the committed ones.
8. [publish.sh](../../scripts/release/publish.sh) creates the GitHub release. A stable one takes its notes from `docs/releases/<version>.md`; a prerelease, or a stable one with no such file, takes GitHub's generated list. [prune.sh](../../scripts/release/prune.sh) keeps the newest 20 prereleases, never touches stable ones, and looks only at tags of the form `v<version>`, so it never deletes `update-feed`. The temporary keychain is always removed.
9. The guard's `released` output is true when the release is out from this commit, published now or by an earlier run. Then a separate `feed` job runs, on a fresh Linux runner (nothing in it needs a Mac) with no build, one at a time across the repo.

No test suite runs here before a prerelease. The suites that work on Linux run earlier, on the pull request ([pr.yml](../../.github/workflows/pr.yml)), but that check isn't required yet, and the Mac-only tests run only by hand or for a stable release (see [Known Gaps](README.md#known-gaps)). Requirements: [release-delivery spec](../../openspec/specs/release-delivery/spec.md).

### The Update Feed

The `feed` job first installs a pinned minisign release, checked against the SHA-256 in [release.yml](../../.github/workflows/release.yml) before it is unpacked or run, in a step with no secret. Then it runs [feed.sh](../../scripts/release/feed.sh), the only step given the update signing secret:

1. Refuse to run unless `GITHUB_REPOSITORY` equals `AGENT_OFFICE_REPO`, the repo the build bakes in.
2. List the published releases tagged `vX.Y.Z` or `vX.Y.Z-pre.N` and pick, by semver, the newest stable one for `stable.json` and the newest of either kind for `prerelease.json`. With no stable release yet, no `stable.json` is written.
3. Download each picked tarball and write its manifest: `{schema: 1, channel, version, tag, url, asset, sha256, size, published_ms}`, with `sha256` and `size` taken from the bytes and `published_ms` from the release, so an unchanged feed rebuilds to the same bytes.
4. Skip a manifest equal to the published one whose signature still verifies. Sign the rest with `minisign -S`, the secret key in a `0600` file under the runner's temp folder that is removed on exit (and by an `always()` step).
5. Verify each new signature with `minisign -V` against the keys in [update-keys.pub](../../macos/signing/update-keys.pub), any one passing, and require a prehashed Ed25519 signature; any failure stops the job before anything is uploaded.
6. Create the `update-feed` release (a prerelease, not latest) if it is missing, then upload the changed manifests and their `.minisig` files with `--clobber`.

Re-running the failed job repairs a failed upload, since it rebuilds both manifests from what is published.
