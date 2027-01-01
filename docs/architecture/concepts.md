# Concepts

Agent Office is a small office between coding agents and the one person they work for. An agent puts a question in front of its owner as a page; the owner answers in a browser; the answer is held until the agent's session takes it, and it reaches that session at least once, tied to the version the owner saw. This page tells that story in neutral terms: the roles, the contracts between them, the rules every binding must keep, and the main flows. It names no tool, operating system or language. How today's tools fill each role is in [the binding pages](bindings/), and how the code does it is in the as-built pages ([runtime](runtime.md), [storage](storage.md), [flows](flows.md), [security](security.md)).

## Roles

This shows the roles and how they reach each other: the owner works through the Owner UI, agents work through the Agent Client, and everything meets in the Office Service.

```mermaid
flowchart LR
  owner["Owner"]
  subgraph UI["Owner UI"]
    browserapp["Browser app"]
    statusmenu["Status menu"]
  end
  client["Agent Client"]
  platform["Platform"]
  subgraph HOST["Agent Host"]
    subgraph SESSION["Agent Session"]
      agent["Agent"]
      integration["Host Integration"]
    end
  end
  subgraph OFFICE["Office Service"]
    pagestore["Page Store"]
    ledger["Answer Ledger"]
    registry["Session Registry"]
    feed["Change Feed"]
    attention["Attention Policy"]
    reopen["Reopen Policy"]
    access["Owner Access"]
  end
  owner -->|"reads and answers"| browserapp
  owner -->|"sees what waits, acts on settings"| statusmenu
  UI -->|"Owner Channel"| OFFICE
  agent -->|"runs"| client
  integration -->|"runs"| client
  client -->|"Agent Channel"| OFFICE
  pagestore --> feed
  ledger --> feed
  registry --> feed
  feed --> attention
  feed --> reopen
  OFFICE -->|"Liveness Check, Wake and Headless Resume"| HOST
  OFFICE -->|"notify, ask consent, open the browser or a session, fetch releases"| platform
  platform -->|"Owner Notification and Consent Prompt"| owner
```

- **Owner:** the one person the office serves. The owner reads pages, answers them, and gives the consents that let anything run unattended. Person-made answers are meant to come only from the owner; the guards keep out accidents and other users, not an agent running as the owner (see [rule 13](#rules-that-hold-everywhere)).
- **Owner UI:** how the owner sees and acts on the office. It has two faces on the same Owner Channel, under the same rules:
  - **Browser app:** lists pages and the Waiting on You list (the question pages still waiting for the owner's answer; see [Glossary](#glossary)), draws each page from the data its agent sent, stages the owner's choices, and sends answers. When a page becomes another type, no choice carries over, and what the owner had typed is listed above the page to copy, never sent. Agent text is drawn as text, or for reports as sanitised markup; it is never run. It shows the unattended setting and Keep Questions on Pages but changes neither.
  - **Status menu:** a small native surface the owner can open at any time, where the Platform offers one. It shows how many pages wait and lists the newest, opens the browser app, shows and changes the update settings, starts an install, changes the unattended setting and Keep Questions on Pages, and stops or starts the office. It never answers a page. Titles in it are agent text, shown as plain text only.
- **Office Service:** one long-running service per owner and per home (the service's private folder, holding its store, its secret and its service details), and the only writer of the office's state. Its parts:
  - **Page Store:** pages, their recent versions, and each page's live state with a revision. A page belongs to the Agent Session that last published it.
  - **Answer Ledger:** every answer, with the version it answers, its kind, its client id, whether a person made it, and its status (held, claimed, taken or set aside), and the agent's replies in their threads. It hands answers out only through fenced claims; a reply is never handed out.
  - **Session Registry:** what is known about each Agent Session: its folder, when it was last heard from, whether a turn is running, what a Headless Resume needs, the host's reference for a Session Link, how many waits are connected right now, and since when there have been none. From these it says whether an answer would reach the session now, in the way its host is woken, and if not, since when.
  - **Change Feed:** every committed change as a small event with a position, and one change that is never stored: whether an answer would reach a session may have changed. Subscribers use it to know when to read again.
  - **Attention Policy:** what is waiting on the owner (the Waiting on You list), and when a page starting to wait raises an Owner Notification.
  - **Reopen Policy:** when a closed Agent Session may be resumed with nobody watching to act on answers, under which guards and limits, and how such a run ends.
  - **Owner Access:** pairing codes, browser sessions, and the Agent Channel secret.
- **Agent:** the worker inside an Agent Session. It publishes pages, keeps their live state current, and acts on the answers it takes.
- **Agent Session:** one conversation of an Agent in the Agent Host, with a stable id. Pages and answers belong to it. At any moment it is running a turn, open but idle, or closed.
- **Agent Client:** the command the Agent and the Host Integration run to talk to the Office Service on the Agent Channel. It keeps no state of its own.
- **Agent Host:** the program that runs Agent Sessions, sends Lifecycle Signals, delivers context into a turn, and can resume a session. What any agent host must provide is its [component contract](bindings/agent-host/README.md).
- **Host Integration:** the part of the Agent Host that speaks for it. The Integration Installer puts it into the Agent Host, and it runs inside each Agent Session: it sends Lifecycle Signals, does In-Turn Delivery, makes the Question Check and gives the Agent its Agent Instructions. It reaches the Office Service only through the Agent Client.
- **Platform:** the operating system and the packaging the Office Service runs on: supervision, private storage, the two channels, prompts and notifications, process control and releases. What any platform must provide is its [component contract](bindings/platform/README.md).

## Contracts

Five contracts join the roles. Each is a promise in both directions.

### Agent to Office Service

The Agent talks to the Office Service only through the Agent Client, on the Agent Channel. It runs the Agent Client as a command, through the Agent Host's Command Access.

- **Pages.** Publish a page (id, type, title, data, optional starting state), naming the Agent Session and its folder. Each publish of an id makes the next version. The next version may have another type: an options, decisions, plan, draft, report or blocks page can become any other of these. Only the owning session may change it, and the reply names the type the page had. A check page or work page never changes type, and no page becomes one, because its rows are live state that a change would erase. Publishing an id another session owns takes the page over, and its held answers then belong to the new session; this is refused while the old owner has an open unattended run. Patch live state, optionally only if the revision is unchanged. Delete a page the session owns; this is refused while any of its answers is held or claimed.
- **Images.** Add an image's bytes and get its id, then name the id in page data. An image that is too large, or isn't one of the types taken, is refused and nothing is stored. The same bytes always get the same id. An image belongs to no session. It is kept while a kept version of some page uses it, and goes with the publish or delete that ends its last use, even if it was added again since. One that no page has used goes a day after it was last added. A publish that names an image no longer held, or one never added, is refused.
- **Reopen request.** A publish may ask for unattended reopen. The request belongs to that version only; a later publish without it withdraws it.
- **Answers.** Count the session's held answers, and take them: the Agent Client claims, writes them out, then acks, in one call. The lower-level verbs (claim, renew, ack and release) are open too (see [Rules That Hold Everywhere](#rules-that-hold-everywhere)). An answer the Agent submits itself is never person-made.
- **Replies.** Reply to a person's message or comment on a page the session owns. The reply joins that message's or comment's thread (see [Glossary](#glossary)); a reply to a reply-back joins the reply-back's thread. A reply carries a client id, so a resend is stored once. It is not an answer: nothing is held, claimed or delivered. Read a thread back, as one entry per line, to see what was already said; a read changes nothing.
- **Wait.** Subscribe to the Change Feed for one session. While subscribed, it counts as a connected wait for that session. A wait never claims. A session needs one only where its host is woken by the Agent; elsewhere a wait with no end is refused. The Owner UI shows when nothing has listened for an idle session for a few seconds, and warns where an answer is stuck because of it.
- **Quiet sessions.** List the [quiet sessions](#glossary), each with the address and the text of the message that asks it to start a wait, or why it can't be messaged. The list changes nothing, and the Office Service sends nothing: an Agent sends the messages through the Agent Host, in a [Reconnect](#flows).
- **Pairing.** Ask Owner Access for a one-use pairing code, to open the Owner UI with.
- **Every request** carries the current Agent Channel secret, read afresh each time. The client retries once if it is refused for the secret, since the service may have restarted in between. Refusals are a code and a detail with no page data in it.

### Agent Host to Office Service

The Host Integration, which runs inside each Agent Session, speaks for the host. It uses the Agent Client too.

- **Lifecycle Signals.** At session start (new, resumed, cleared or compacted), when the owner submits a prompt, after each tool step, when a turn stops and, where the host tells, when the owner interrupts one, it reports the session id, the folder, what a Headless Resume would need, and the host's own reference for the session if it has one. The Session Registry records the session as heard from and moves its turn between running and idle. A start from compaction happens mid-turn, so it leaves the turn as it was. Each signal says whether it came from the session's main Agent or from a helper agent it started.
- **In-Turn Delivery.** At a prompt, after a tool step, or at a turn's stop, it claims a few held answers, writes them into the Agent's context within a size budget below the host's limit, and only then acks them. If the write fails it releases them; if it gives up before writing, their leases lapse and they return to held. Only the session's main Agent gets answers, never a helper agent it started.
- **At session start.** It claims nothing. If answers are held or the session owns pages, it adds a short note to the Agent's context with the held count and, where the Agent keeps a wait, a reminder to have one running.
- **At a turn's stop.** With answers to give, it keeps the turn going and hands them over, with a line to start the wait again. With none, if the session owns pages and has no connected wait, it keeps the turn going once to remind the Agent to start a wait. It never keeps a turn going twice in a row.
- **No wait reminder when nobody can act on it.** In a host woken by the service there is none at all. Elsewhere, when nobody attends the session, or an unattended run is open on it, neither the start note nor the stop reminder is given, and a stop delivery leaves out the restart line.
- **Question Check.** While the owner has Keep Questions on Pages on, it refuses a tool of the host that would ask the owner something outside Agent Office, before the tool runs, and tells the Agent to publish a page instead. A helper agent's question is refused too. It reads the setting from the Office Service for each such question; nothing on the Agent Channel can change it. It sends no signal and takes no answer. If the setting can't be read, or nobody attends the session, the tool runs. A question typed as ordinary text can't be refused, so while the setting is on, the integration also tells the Agent at session start that questions go on pages.
- **Never in the way.** The integration must never fail or stall the Agent's turn. On any error it delivers nothing and lets the turn go on, and it gives up well inside the host's time limit.

### Office Service to Agent Host

Each session is asked about through the binding of its own host. The Reopen Policy uses the Liveness Check and Headless Resume, a Wake by the service uses the Liveness Check too, and the Session Link serves the owner.

- **Liveness Check.** Is this Agent Session open anywhere, and how long ago did its record last change? If the check can't tell, the Office Service doesn't act: it neither resumes the session nor wakes it.
- **Wake.** Start a turn in an Agent Session that is open but idle, because it has held answers. This is for a host that is woken by the service, through a command run from outside the session. It claims nothing; the Host Integration delivers the answers in the turn it starts. An answer causes at most one wake, and one more each time another session takes its page over, because each wake spends a turn of the owner's; the rare exceptions are in [decision 0003](../decisions/0003-wake-codex-by-queue.md#decision). The other way is a wait the Agent keeps running ([the two ways](bindings/agent-host/README.md#wake-optional)).
- **Headless Resume.** Start a closed Agent Session again by id, in its folder, with nobody attending, with a fixed note and the answers as its input. The run is pre-approved to run the Agent Client without asking, and never stops on a prompt; what else it may do must be bounded, by a limit that its host's binding states and enforces ([Headless Resume](bindings/agent-host/README.md#headless-resume-optional)). The one host that can be resumed today falls short of that ([known gaps](README.md#known-gaps)). The service caps how long it runs, renews its claims while it lives, and can end it at any time.
- **Session Link.** What address brings this session up in the host's own app, and what is the control called? The host's reference for the session goes in; a session without one, or with one not in the host's form, has no link.

### Owner UI to Office Service

The Owner UI talks to the Office Service only on the Owner Channel.

- **Pairing.** Trade a one-use pairing code for a browser session. The browser app gets its code from the Agent Client and keeps the session in a cookie the page's script can't read. The status menu asks for its own code on the Agent Channel, as the Agent Client does, and trades it at once in the same process; it keeps the session in memory only, and pairs again when the service no longer knows it. A browser session lasts until it goes unused for 30 days.
- **Reads stamped with a position.** Every list or page read carries the Change Feed position it was taken at, so the Owner UI can tell which events it has already seen.
- **A page's images.** Read an image's bytes by naming the page and the image. Only an image that a kept version of that page uses is given; anything else is "not found", whether the page, the image or the use is missing. A read changes nothing.
- **Person-made answers.** An answer names the version it answers and carries a client id. Sending it again with the same client id returns the same answer, so the Owner UI can retry until the service saves it once or refuses it. Every answer that arrives here is person-made. Its kind is an answer to the page's own form, a message to the agent, or a comment on something on the page: selected words, or a whole item such as an option. A comment names what it is on. The Owner UI has one way to make one, and the Agent tells from its words whether it is a question, which gets an answer and changes nothing, or feedback, which it may act on in its own work. A comment can also be marked as an *Ask*, a question for certain; the Owner UI no longer makes these, but the service still takes them and keeps those already made. A message may name a thread, the id of its first entry, which makes it a reply-back in that thread; a comment can be replied back to at once, and a message once it has an Agent's reply.
- **Subscribe.** Open the Change Feed, then read (see the rules below).
- **Owner actions.** Pin a page. Open its Agent Session in the Agent Host's app, where there is a Session Link: the request names the page, never an address. Delete a page, stating the held count the owner was shown: its held answers are deleted with it, and the delete is refused while any answer is claimed or the count has changed. Stop (see [Glossary](#glossary)): end the open unattended run of the page's owning session and set aside its held answers, and those claimed since the run began, on all that session's pages. Change the unattended setting, Keep Questions on Pages and the update settings, check for an update and start an install (today from the status menu); turning on unattended reopen or automatic installs needs the Platform's Consent Prompt whichever face asks, and nothing on the Owner Channel can skip it.
- **Guarded requests.** Each request must name the service's own address, and any origin it carries must be the service's own. Every API request carries a custom header, and every changing request carries its origin, so a web page on another site can neither read nor change anything.

### Office Service to Platform

The Office Service needs the Platform to give it a private home, carry both channels, hold its single-instance lock, open the browser (and a session's address in the app that handles it), pass a child process its arguments with no shell between, and lay out the install. Where the Platform offers them, the service also relies on it for supervision, owner notification, the consent prompt, a status menu for the Owner UI, ending a group of processes together, and release packaging. Self-update relies on three more: fetching a published release and its signed manifest, checking a release's signature against the project's own identity, and a supervised restart, so the service can exit on purpose and come back as the new build. Turning on automatic installs needs the consent prompt, as turning on unattended reopen does. Each capability is spelled out in the [platform component contract](bindings/platform/README.md).

## Rules That Hold Everywhere

Every binding keeps these. A second agent host or platform can be tested against each one.

1. **Delivery is at least once and fenced by claim tokens.** Every delivery is claim, write, then ack. A claim gives each answer its own random token and a 30-second lease. Only the current token can renew, ack or release it; any other token is refused as a lost lease. The ack comes only after the write is complete, and a failed write releases the claim. Acking a taken answer again with its own token succeeds and changes nothing. So an answer is never lost by a failed delivery, and no two claimers hold it at once; a crash between write and ack can deliver it twice.
2. **A claim that lapses returns the answer to held.** A sweep every few seconds returns each claimed answer whose lease has ended to held, with its token cleared. The one exception is an answer an open unattended run has listed: it stays claimed until that run ends. A claimer whose write is slow renews its leases to keep them.
3. **A write commits before its change goes out.** The Office Service has one writer, and writes run one at a time. A write queues its events and sends them only if it commits; a write that rolls back sends nothing. One change is never stored, so it follows no commit: that an answer may now reach a session, or no longer does. The Office Service announces it once a session's connected waits have gone from none to one or back, and when it holds back a session's wake for a reason that doesn't pass by itself, or finds an answer there stuck. A read asks about the session after taking its position, so it misses no change in the waits. A session that closes with no answer held is announced by nothing, and the next read shows it. Nor is one that opens again: it sends nothing until its next turn, so an open page goes on saying that it isn't listening until the page is next read.
4. **Changes say "read again" and carry a position.** An event carries ids, numbers and statuses, never page content or titles. Its position is a boot id, new each time the store opens, and a sequence number counting up from 1 within that boot. Nothing is replayed: a subscriber that falls too far behind gets one resync event and must read everything again.
5. **Subscribe first, then read.** A reader opens the Change Feed before it reads. Each read carries the position it was taken at, and the reader acts on every event it can't prove it has already seen; reading again too often is safe, missing a change is not. When the feed reopens, or a resync arrives, it reads everything again.
6. **An answer is bound to the version it answers.** Every answer records the version it answers and the type of page that version was, and is checked and read as that type even after the page has become another. An answer to the page's own form must be for the current version, or it is refused as stale. While the Agent is making the next version (the page is marked as being rewritten) every answer to the form is refused, whoever made it. A message or comment may name any version still kept. A client id is stored once per page: the same client id with the same content returns the first answer, and with other content it is refused. A page id never reuses a version number, even after the page is deleted.
7. **Only person-made answers count for Waiting on You or start a reopen.** An answer is person-made only if it came through the Owner Channel. Nothing sent on the Agent Channel is person-made, whatever it says about itself. A question page (an options, decisions, plan, draft or blocks page: one that asks the owner something through its own form) is waiting on the owner while it is neither closed nor being rewritten and its current version has no person-made answer to its form that is held, claimed or taken.
8. **A reopen needs two keys.** The first is the owner's consent, given through the Platform's Consent Prompt outside the browser. No request can turn the setting on without it, and turning it off needs no prompt. The second is a page version that asked for reopen. An answer can start a run only if it was made by a person while its version was current and asking, after the setting was last turned on, and after the page's last Stop, and only while the page's current version still asks. A plain comment on a page that is waiting on the owner passes these but starts no run by itself ([flows](#flows)). The setting must still be on when a run starts.
9. **The Agent Channel is owner-only, with a secret that changes on every start.** Every request must pass two checks. The caller must be the same user as the service, as the channel itself reports. The request must also carry the current secret, compared in constant time. The secret is fresh random bytes on each start, kept in an owner-only file and never put on a command line.
10. **The pairing code never appears where another local process or the server log could read it.** The code is one use and lasts 10 minutes, and only its hash is stored. It never appears in a process's arguments, on the Agent Client's output, or in a log. For the browser app it rides in the part of the address the browser never sends to a server, and the browser app removes it from the address bar and history before making any request. For a native client such as the status menu, it stays in the one process that asked for it, which trades it at once.
11. **A reopen never runs while the session is open elsewhere.** Resuming a session that is still open would split its history ([decision 0001](../decisions/0001-wake-idle-session.md)). A run starts only when the Liveness Check says the session is closed and its record has been quiet for 20 seconds. A check that can't tell counts as open. When the binding can't find the host's session records, the run is held back too ([as built](bindings/agent-host/claude-code.md)). A session has at most one open run, and the Agent Host must have reported on it at least once.
12. **Logs never hold page content, titles or secrets.** Logs hold routes, ids, error codes, outcomes and exit codes. They never hold page data, titles, answers, the reopen note, folders, a session's environment, pairing codes, browser session tokens or the Agent Channel secret. Error replies follow the same rule.
13. **Agents are trusted; the guards are against accidents and other users.** Agents run as the owner and are trusted. Person-made answers, the two keys of a reopen, the Question Check and the owner-only Agent Channel guard against mistakes, other users on the machine and other web sites, not against a hostile agent running as the owner. Such an agent could get a pairing code and answer as a browser. See the [threat model](security.md#threat-model).

## Flows

This shows one answer's trip, from publish to the Agent, with the three ways it can reach the Agent Session. The second, a Wake, has two forms.

```mermaid
sequenceDiagram
  participant A as Agent
  participant C as Agent Client
  participant H as Host Integration
  participant O as Office Service
  participant U as Owner UI
  A->>C: publish a page
  C->>O: publish on the Agent Channel
  O-->>U: change event, read again
  U->>O: read the page
  Note over U: The owner answers
  U->>O: person-made answer for the version shown
  Note over O: The answer is held
  alt The turn is running
    H->>C: run at a prompt, tool step or stop
    C->>O: claim
    C->>A: write the answers into the turn
    C->>O: ack
  else The session is open but idle, and its host is woken by the service
    O->>A: Wake, which starts a turn
    H->>C: run at the prompt
    C->>O: claim
    C->>A: write the answers into the turn
    C->>O: ack
  else The session is open but idle, and its Agent keeps a wait
    O-->>C: the wait hears of held answers and exits
    Note over A: The Agent Host wakes the Agent
    A->>C: take
    C->>O: claim
    C->>A: write the answers
    C->>O: ack
  else The session is closed
    O->>O: Reopen Policy checks its guards and claims
    O->>A: Headless Resume with the answers as input
    O->>O: ack when the run ends well
  end
```

The as-built steps are in [flows.md](flows.md#publish-answer-delivery), and the states an answer moves through are in its [answer lifecycle diagram](flows.md#answer-lifecycle).

- **Publish.** The Agent publishes a page. The Page Store makes the next version and records the owning session. A new version of a question page or a report clears its status, result, closed flag and rewriting flag, so it asks afresh; one of another type empties the live state. The Change Feed tells subscribers to read again, and the Attention Policy may notify the owner.
- **Rewrite.** When the page isn't good to answer as it stands, because the owner's words undid it or because the Agent is making the next version or having it reviewed, the Agent marks it as being rewritten, with its reason. The page stops waiting on the owner and takes no answer to its form; messages and comments still go through, and the owner's unsent choices are kept. Publishing the next version ends it. Only the Agent can end it: the owner has no unlock, and can delete the page. An Agent that has lost its context finds such a page by asking for its held answers, which also names its pages being rewritten.
- **Owner answers.** The Owner UI stages the owner's choices until they submit, then sends them tied to the version shown, with a client id. The Answer Ledger checks the version and the shape, stores the answer as held, and announces it.
- **Answer reaches the Agent.**
  - *The turn is running:* the Host Integration delivers it at the next prompt, tool step or stop, by claim, write, ack.
  - *The session is open but idle, and its Agent keeps a wait:* the wait hears that answers are held and exits, the Agent Host wakes the Agent, and the Agent takes them by claim, write, ack. Without a wait, the answers stay held until the session's next turn, which the owner's next prompt or a Reconnect (below) starts.
  - *The session is open but idle, and its host is woken by the service:* the Office Service checks that the session is open, notes the wake, and runs the host's command once. That starts a turn, in which the Host Integration delivers as at any prompt. A turn the owner interrupted isn't followed by a wake: the answers come with the owner's next message. If a wake brings nothing, it isn't repeated for the same answers, and the Owner UI says the session isn't listening.
  - *The session is closed:* the answers stay held. The Reopen Policy may resume the session if both keys are in place (see below).
  - In each case the Agent then sets the page's status and result, and closes it when it is done.
- **Reconnect.** A wait stops when the Agent Host does, so after a restart a session can be open again with nothing listening. A Reconnect gets the wait back. The owner asks any Agent Session for one. Its Agent lists the quiet sessions and, through the host's [Session Messaging](bindings/agent-host/README.md#what-it-must-provide), sends one fixed message to each that is open, idle and has an address. The message starts a turn, in which the Host Integration delivers held answers as it does at a prompt, and the Agent starts its wait again. The asking Agent then lists again, and tells the owner which sessions are listening and which it couldn't reach. Only the owner starts a Reconnect, and it never opens or resumes a session. As-built steps: [reconnect a quiet session](flows.md#reconnect-a-quiet-session).
- **Unattended reopen.** The Reopen Policy looks for sessions holding answers that pass both keys and may start a run. A plain comment, or a message in its thread, may not while its page is waiting on the owner: it rides along with the next run, or starts one once the page stops waiting. An Ask may at any time. The policy checks its guards (the answer has settled, meaning the newest answer that may start a run is a few seconds old so a burst goes in one run; enough time since the last run; a free run slot; the folder exists; the Agent Host is installed; the session is closed and quiet). Then it opens a run and claims the answers in one step, comments that ride along last, and resumes the session headless. A run that succeeds acks its answers. One that fails or times out releases them, and an answer is set aside after three such runs. The owner's [Stop](#glossary) ends the run and sets aside that session's held answers, and those claimed since the run began, on all its pages, not only the run's own; later answers can start a new run. As-built steps: [unattended reopen](flows.md#unattended-reopen).
- **Self-update.** The Office Service checks for a newer release now and then. It reads the manifest only after its signature verifies against a key built into the service, and tells the owner through an Owner Notification. It installs when the owner or an agent asks, or on its own at a quiet moment once the owner has said yes in the Consent Prompt. Before anything is replaced, the release must match the manifest, pass the Platform's signature check, and open a copy of the store; no unattended run may be open. Then the service swaps itself, keeping the build it replaced, and exits; the Supervisor starts the new build, and the new build records how the install went and brings the Host Integration up to its own version. Nothing is rolled back, with one exception: a new build that fails before it first serves, while the store's schema is still the old build's, puts the kept build back, and that version is set aside so it isn't installed again on its own. The store itself is never restored. As-built steps: [self-update](flows.md#self-update).
- **Pairing.** The owner, the status menu, or a click on an Owner Notification asks the Agent Client to open the browser app. The Agent Client gets a one-use code from Owner Access, and the Platform's Browser Opener opens the app with the code in the address. The browser app trades the code for a browser session. The status menu pairs itself on the native path: it asks Owner Access for a code on the Agent Channel and trades it at once, in the same process. As-built steps: [pairing](security.md#pairing-and-the-session-cookie).

## Glossary

- **Agent Host:** the program that runs Agent Sessions. Also called an *agent provider*; this documentation says Agent Host.
- **Model provider:** whoever serves the model an agent host runs. Out of scope: Agent Office never talks to a model, only to the agent host and its sessions.
- **Binding:** one real tool or operating system filling a component's role, such as one of today's agent hosts, or today's platform. Each binding has its own page among [the binding pages](bindings/).
- **Component contract:** what any agent host, or any platform, must provide. Each lives in the `README.md` of its component folder under [the binding pages](bindings/). Not to be confused with the [Contracts](#contracts) between roles on this page.
- **Host Integration:** what the Integration Installer puts into the Agent Host so that it sends Lifecycle Signals, does In-Turn Delivery, makes the Question Check, and gives the Agent its Agent Instructions.
- **Keep Questions on Pages:** the owner's setting, off until turned on, that every question to the owner goes on a page. The *Question Check* is how the Host Integration holds an Agent to it, as far as the host allows.
- **Question page:** a page that asks the owner something through its own form: an options, decisions, plan, draft or blocks page. Reports, check pages and work pages don't.
- **Page:** what an Agent publishes. It has an id, a type, a title, an owning session, a current version and live state.
- **Version:** each publish of a page id makes the next one. It keeps the type it was published as; the page's type is its current version's. Only the most recent few are kept.
- **Live state:** small data on a page (a status line, a result, check steps, work rows) that the Agent changes without a new version. It carries a revision for "only if unchanged" changes.
- **Image:** a picture an Agent adds before it publishes, so page data can name it. Its id is worked out from its bytes, so the same picture is stored once however many pages show it.
- **Answer:** what is sent to a page. Its kind is an *answer* to the page's own form, a *message* to the agent, or a *comment* on something on the page (selected words, or a whole item). A plain comment is a question or feedback, which the agent tells from its words: it answers a question and changes nothing because of it, and may act on feedback. An *Ask* is a comment marked as a question, from before the browser had one button for both. None of them authorises anything consequential, such as an outward write or a delete; only an answer to the page's own form does.
- **Client id:** the sender's id for one answer or reply, so a resend is stored once.
- **Reply:** the agent's answer, in place, to a person's message or comment. It is not an answer: it has no status and is never delivered. It stays until its page is deleted.
- **Thread:** a person's message or comment, then the agent's replies to it and the owner's reply-backs (messages that name the thread), in time order. One level deep. A thread's entries, and every comment, are kept until their page is deleted.
- **Person-made:** an answer that came from the owner through the Owner UI.
- **Status menu:** the Owner UI's native face: a persistent native surface that shows what waits and the update state, and changes settings; it never answers a page.
- **Held, claimed, taken, set aside:** an answer's statuses. Held is waiting to be taken. Claimed is out with one claimer. Taken is delivered. Set aside is kept but never delivered again, after a Stop or repeated failed runs.
- **Claim, token, lease:** a fenced hold on held answers. Each answer gets its own token and a lease that runs out unless renewed.
- **Waiting on You:** the question pages that are waiting on the owner. It is worked out on each read, not stored.
- **Position:** a boot id and a sequence number on every change and every read, so a reader can tell what it has seen.
- **Turn:** one stretch of an Agent's work, from a prompt to its stop.
- **Wait:** an Agent Client call that subscribes to the Change Feed for its session and exits when that session has held answers. It never claims.
- **Wake:** a new turn in an Agent Session that is open but idle, because it has held answers. The Agent's wait brings it about by ending, or the Office Service by running the host's command.
- **Listening:** an idle session is listening when an answer would reach it now: a wait is connected, or the Office Service would wake it. Its host's binding says which.
- **Quiet session:** an Agent Session whose Agent should keep a wait, with something to hear about and nothing listening: it owns an open page, or a page of any kind with a held answer, and has no connected wait and no open unattended run. A session of a host woken by the service is never one. A work page never counts as open here, and a check page counts only while one of its steps is pending or running.
- **Reconnect:** the owner asking one Agent Session to message the quiet ones, so that each starts its wait again.
- **Run:** one Headless Resume of a closed session by the Reopen Policy, with the answers it claimed and how it ended.
- **Stop:** the owner's action on a page that ends the open unattended run of the page's owning session, and sets aside every answer held, or claimed since the run began, on that session's pages up to that moment. With no open run it changes nothing.
- **Home:** the Office Service's private folder, holding its store, its secret and its service details.
- **Agent Channel:** the owner-only local channel the Agent Client uses.
- **Owner Channel:** the local-only HTTP listener the Owner UI uses.
