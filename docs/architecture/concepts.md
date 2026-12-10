# Concepts

Agent Office is a small office between coding agents and the one person they work for. An agent puts a question in front of its owner as a page; the owner answers in a browser; the answer is held until the agent's session takes it, and it reaches that session once, tied to the version the owner saw. This page tells that story in neutral terms: the roles, the contracts between them, the rules every binding must keep, and the main flows. It names no tool, operating system or language. How today's tools fill each role is in [the binding pages](bindings/), and how the code does it is in the as-built pages ([runtime](runtime.md), [storage](storage.md), [flows](flows.md), [security](security.md)).

## Roles

This shows the roles and how they reach each other: the owner works through the Owner UI, agents work through the Agent Client, and everything meets in the Office Service.

```mermaid
flowchart LR
  owner["Owner"]
  ui["Owner UI"]
  client["Agent Client"]
  platform["Platform"]
  subgraph HOST["Agent Host"]
    subgraph SESSION["Agent Session"]
      agent["Agent"]
    end
    integration["Host integration"]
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
  owner -->|"reads and answers"| ui
  ui -->|"Owner Channel"| OFFICE
  agent -->|"runs"| client
  integration -->|"runs"| client
  client -->|"Agent Channel"| OFFICE
  pagestore --> feed
  ledger --> feed
  registry --> feed
  feed --> attention
  feed --> reopen
  OFFICE -->|"liveness and headless resume"| HOST
  OFFICE -->|"notify, ask consent, open the browser"| platform
  platform -->|"Owner Notification and Consent Prompt"| owner
```

- **Owner:** the one person the office serves. The owner reads pages, answers them, and gives the consents that let anything run unattended. Only the owner makes person-made answers.
- **Owner UI:** the app in the owner's browser. It lists pages and the Waiting on You list, draws each page from the data its agent sent, stages the owner's choices, and sends answers. Agent text is only ever drawn as text, never run.
- **Office Service:** one long-running service per owner and per home, and the only writer of the office's state. Its parts:
  - **Page Store:** pages, their recent versions, and each page's live state with a revision. A page belongs to the Agent Session that last published it.
  - **Answer Ledger:** every answer, with the version it answers, its kind, its client id, whether a person made it, and its status (held, claimed, taken or set aside). It hands answers out only through fenced claims.
  - **Session Registry:** what is known about each Agent Session: its folder, when it was last heard from, whether a turn is running, what a headless resume needs, and how many waits are connected right now.
  - **Change Feed:** every committed change as a small event with a position. Subscribers use it to know when to read again.
  - **Attention Policy:** what is waiting on the owner (the Waiting on You list), and when a page starting to wait raises an Owner Notification.
  - **Reopen Policy:** when a closed Agent Session may be resumed with nobody watching to act on answers, under which guards and limits, and how such a run ends.
  - **Owner Access:** pairing codes, browser sessions, and the Agent Channel secret.
- **Agent:** the worker inside an Agent Session. It publishes pages, keeps their live state current, and acts on the answers it takes.
- **Agent Session:** one conversation of an Agent in the Agent Host, with a stable id. Pages and answers belong to it. At any moment it is running a turn, open but idle, or closed.
- **Agent Client:** the command the Agent and the host integration run to talk to the Office Service on the Agent Channel. It keeps no state of its own.
- **Agent Host:** the program that runs Agent Sessions, sends lifecycle signals, delivers context into a turn, and can resume a session. What any agent host must provide is its [component contract](bindings/agent-host/README.md).
- **Platform:** the operating system and the packaging the Office Service runs on: supervision, private storage, the two channels, prompts and notifications, process control and releases. What any platform must provide is its [component contract](bindings/platform/README.md).

## Contracts

Five contracts join the roles. Each is a promise in both directions.

### Agent to Office Service

The Agent talks to the Office Service only through the Agent Client, on the Agent Channel.

- **Pages.** Publish a page (id, type, title, data, optional starting state), naming the Agent Session and its folder. Each publish of an id makes the next version. Patch live state, optionally only if the revision is unchanged. Delete a page the session owns; this is refused while any of its answers is held or claimed.
- **Reopen request.** A publish may ask for unattended reopen. The request belongs to that version only; a later publish without it withdraws it.
- **Answers.** Count the session's held answers, and claim, renew, ack and release them (see [Rules That Hold Everywhere](#rules-that-hold-everywhere)). An answer the Agent submits itself is never person-made.
- **Wait.** Subscribe to the Change Feed for one session. While subscribed, it counts as a connected wait for that session. A wait never claims.
- **Pairing.** Ask Owner Access for a one-use pairing code, to open the Owner UI with.
- **Every request** carries the current Agent Channel secret, read afresh each time. The client retries once if it is refused for the secret, since the service may have restarted in between. Refusals are a code and a detail with no page data in it.

### Agent Host to Office Service

The host integration, which the Agent Host runs inside each Agent Session, speaks for the host. It uses the Agent Client too.

- **Lifecycle signals.** At session start (new, resumed, cleared or compacted), when the owner submits a prompt, after each tool step, and when a turn stops, it reports the session id, the folder, and what a headless resume would need. The Session Registry records the session as heard from and moves its turn between running and idle. A start from compaction happens mid-turn, so it leaves the turn as it was.
- **In-turn delivery.** At a prompt, after a tool step, or at a turn's stop, it claims a few held answers, writes them into the Agent's context within the host's size limit, and only then acks them. If the write fails it releases them. Only the session's main Agent gets answers, never a helper agent it started.
- **At a turn's stop.** With answers to give, it keeps the turn going and hands them over. With none, if the session owns pages and has no connected wait, it keeps the turn going once to remind the Agent to start a wait. It never keeps a turn going twice in a row.
- **Never in the way.** The integration must never fail or stall the Agent's turn. On any error it delivers nothing and lets the turn go on, and it gives up well inside the host's time limit.

### Office Service to Agent Host

Only the Reopen Policy calls the Agent Host.

- **Liveness question.** Is this Agent Session open anywhere, and how long ago did its record last change? An answer the check can't read counts as open.
- **Headless resume.** Start a closed Agent Session again by id, in its folder, with nobody attending, with a fixed note and the answers as its input, allowed to run only the Agent Client. The service caps how long it runs, renews its claims while it lives, and can end it at any time.

### Owner UI to Office Service

The Owner UI talks to the Office Service only on the Owner Channel.

- **Pairing.** Trade a one-use pairing code for a browser session, held in a cookie the page's script can't read. A browser session lasts until it goes unused for 30 days.
- **Reads stamped with a position.** Every list or page read carries the Change Feed position it was taken at, so the Owner UI can tell which events it has already seen.
- **Person-made answers.** An answer names the version it answers and carries a client id. Sending it again with the same client id returns the same answer, so the Owner UI can retry until the service saves it once or refuses it. Every answer that arrives here is person-made. Its kind is an answer to the page's own form, a message to the agent, or a comment on selected report text.
- **Subscribe.** Open the Change Feed, then read (see the rules below).
- **Owner actions.** Pin a page, delete one (stating the held count the owner was shown), stop a page's unattended run, and change the unattended setting. Turning it on needs the Platform's Consent Prompt.
- **Guarded requests.** Each request must name the service's own address, and any origin it carries must be the service's own. Every API request carries a custom header, and every changing request carries its origin, so a web page on another site can neither read nor change anything.

### Office Service to Platform

The Office Service needs the Platform to keep it running, give it a private home, carry both channels, hold its single-instance lock, notify the owner, ask the owner for consent outside the browser, open the browser, start and end processes, and install and package it. Each need is spelled out in the [platform component contract](bindings/platform/README.md).

## Rules That Hold Everywhere

Every binding keeps these. A second agent host or platform can be tested against each one.

1. **Delivery is at least once and fenced by claim tokens.** Every delivery is claim, write, then ack. A claim gives each answer its own random token and a 30-second lease. Only the current token can renew, ack or release it; any other token is refused as a lost lease. The ack comes only after the write is complete, and a failed write releases the claim. Acking a taken answer again with its own token succeeds and changes nothing. So an answer is never lost, and no two claimers hold it at once; a crash between write and ack can deliver it twice.
2. **A claim that lapses returns the answer to held.** A sweep every few seconds returns each claimed answer whose lease has ended to held, with its token cleared. The one exception is an answer an open unattended run has listed: it stays claimed until that run ends. A claimer whose write is slow renews its leases to keep them.
3. **A write commits before its change goes out.** The Office Service has one writer, and writes run one at a time. A write queues its events and sends them only if it commits; a write that rolls back sends nothing.
4. **Changes say "read again" and carry a position.** An event carries ids, numbers and statuses, never page content or titles. Its position is a boot id, new each time the store opens, and a sequence number counting up from 1 within that boot. Nothing is replayed: a subscriber that falls too far behind gets one resync event and must read everything again.
5. **Subscribe first, then read.** A reader opens the Change Feed before it reads. Each read carries the position it was taken at, and the reader acts only on events with a higher sequence number or a different boot. When the feed reopens, or a resync arrives, it reads everything again.
6. **An answer is bound to the version it answers.** Every answer records the version it answers. An answer to the page's own form must be for the current version, or it is refused as stale. A message or comment may name any version still kept. A client id is stored once per page: the same client id with the same content returns the first answer, and with other content it is refused. A page id never reuses a version number, even after the page is deleted.
7. **Only person-made answers count for Waiting on You or start a reopen.** An answer is person-made only if it came through the Owner Channel. Nothing sent on the Agent Channel is person-made, whatever it says about itself. A question page is waiting on the owner while it isn't closed and its current version has no person-made answer to its form that is held, claimed or taken.
8. **A reopen needs two keys.** The first is the owner's consent, given through the Platform's Consent Prompt outside the browser. No request can turn the setting on without it, and turning it off needs no prompt. The second is a page version that asked for reopen. An answer can start a run only if it was made on that version while it asked, by a person, after the setting was last turned on, and after the page's last Stop. The setting must still be on when a run starts.
9. **The Agent Channel is owner-only, with a secret that changes on every start.** Every request must pass two checks. The caller must be the same user as the service, as the channel itself reports. The request must also carry the current secret, compared in constant time. The secret is fresh random bytes on each start, kept in an owner-only file and never put on a command line.
10. **The pairing code never appears where another local process or the server log could read it.** The code is one use and lasts 10 minutes, and only its hash is stored. It never appears in a process's arguments, on the Agent Client's output, or in a log. It rides in the part of the address the browser never sends to a server, and the Owner UI removes it from the address bar and history before making any request.
11. **A reopen never runs while the session is open elsewhere.** Resuming a session that is still open would split its history ([decision 0001](../decisions/0001-wake-idle-session.md)). A run starts only when the liveness check says the session is closed and its record has been quiet for 20 seconds. A session has at most one open run, and the Agent Host must have reported on it at least once. Today's liveness check has one case that reads as closed without proof, which leaves the quiet check to stand alone ([today's agent host](bindings/agent-host/claude-code.md)).
12. **Logs never hold page content, titles or secrets.** Logs hold routes, ids, error codes, outcomes and exit codes. They never hold page data, titles, answers, the reopen note, folders, a session's environment, pairing codes, browser session tokens or the Agent Channel secret. Error replies follow the same rule.

## Flows

This shows one answer's trip, from publish to the Agent, with the three ways it can reach the Agent Session.

```mermaid
sequenceDiagram
  participant A as Agent
  participant C as Agent Client
  participant H as Host integration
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
    H->>O: claim
    H->>A: write the answers into the turn
    H->>O: ack
  else The session is open but idle
    O-->>C: the wait hears of held answers and exits
    C-->>A: the Agent Host wakes the Agent
    A->>C: take
    C->>O: claim
    C->>A: write the answers
    C->>O: ack
  else The session is closed
    O->>O: Reopen Policy checks its guards and claims
    O->>A: headless resume with the answers as input
    O->>O: ack when the run ends well
  end
```

The as-built steps are in [flows.md](flows.md#publish-answer-delivery), and the states an answer moves through are in its [answer lifecycle diagram](flows.md#answer-lifecycle).

- **Publish.** The Agent publishes a page. The Page Store makes the next version, clears a question page's status and result, and records the owning session. The Change Feed tells subscribers to read again, and the Attention Policy may notify the owner.
- **Owner answers.** The Owner UI stages the owner's choices until they submit, then sends them tied to the version shown, with a client id. The Answer Ledger checks the version and the shape, stores the answer as held, and announces it.
- **Answer reaches the Agent.**
  - *The turn is running:* the host integration delivers it at the next prompt, tool step or stop, by claim, write, ack.
  - *The session is open but idle:* the Agent's wait hears that answers are held and exits, the Agent Host wakes the Agent, and the Agent takes them by claim, write, ack. Without a wait, the answers stay held until the owner's next prompt.
  - *The session is closed:* the answers stay held. The Reopen Policy may resume the session if both keys are in place (see below).
  - In each case the Agent then sets the page's status and result, and closes it when it is done.
- **Unattended reopen.** The Reopen Policy looks for sessions holding answers that pass both keys. It checks its guards (the answer has settled, enough time since the last run, a free run slot, the folder exists, the Agent Host is installed, the session is closed and quiet). Then it opens a run and claims the answers in one step, and resumes the session headless. A run that succeeds acks its answers. One that fails or times out releases them, and an answer is set aside after three such runs. The owner's Stop ends the run and sets its answers aside. As-built steps: [unattended reopen](flows.md#unattended-reopen).
- **Pairing.** The owner, or a click on an Owner Notification, asks the Agent Client to open the Owner UI. The Agent Client gets a one-use code from Owner Access, and the Platform's Browser Opener opens the UI with the code in the address. The Owner UI trades the code for a browser session. As-built steps: [pairing](security.md#pairing-and-the-session-cookie).

## Glossary

- **Agent host:** the program that runs agent sessions. Also called an *agent provider*; this documentation says agent host.
- **Model provider:** whoever serves the model an agent host runs. Out of scope: Agent Office never talks to a model, only to the agent host and its sessions.
- **Binding:** one real tool or operating system filling a component's role, such as today's agent host or today's platform. Each binding has its own page among [the binding pages](bindings/).
- **Component contract:** what any agent host, or any platform, must provide. Each lives in the `README.md` of its component folder under [the binding pages](bindings/). Not to be confused with the [Contracts](#contracts) between roles on this page.
- **Host integration:** what the Integration Installer puts into the Agent Host so that it sends lifecycle signals, does in-turn delivery, and gives the Agent its instructions.
- **Page:** what an Agent publishes. It has an id, a type, a title, an owning session, a current version and live state.
- **Version:** each publish of a page id makes the next one. Only the most recent few are kept.
- **Live state:** small data on a page (a status line, a result, check steps, work rows) that the Agent changes without a new version. It carries a revision for "only if unchanged" changes.
- **Answer:** what is sent to a page. Its kind is an *answer* to the page's own form, a *message* to the agent, or a *comment* on selected report text.
- **Client id:** the sender's id for one answer, so a resend is stored once.
- **Person-made:** an answer that came from the owner through the Owner UI.
- **Held, claimed, taken, set aside:** an answer's statuses. Held is waiting to be taken. Claimed is out with one claimer. Taken is delivered. Set aside is kept but never delivered again, after a Stop or repeated failed runs.
- **Claim, token, lease:** a fenced hold on held answers. Each answer gets its own token and a lease that runs out unless renewed.
- **Waiting on You:** the question pages that are waiting on the owner. It is worked out on each read, not stored.
- **Position:** a boot id and a sequence number on every change and every read, so a reader can tell what it has seen.
- **Turn:** one stretch of an Agent's work, from a prompt to its stop.
- **Wait:** an Agent Client call that subscribes to the Change Feed for its session and exits when that session has held answers. It never claims.
- **Run:** one headless resume of a closed session by the Reopen Policy, with the answers it claimed and how it ended.
- **Stop:** the owner's button that ends a page's unattended run and sets its answers aside.
- **Home:** the Office Service's private folder, holding its store, its secret and its service details.
- **Agent Channel:** the owner-only local channel the Agent Client uses.
- **Owner Channel:** the local-only HTTP listener the Owner UI uses.
