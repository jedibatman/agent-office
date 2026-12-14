# Flows

This page covers the [flows](concepts.md#flows) in today's build: publish, the owner's answer, and the three ways an answer reaches the Agent Session (In-Turn Delivery, Wake, and an unattended reopen by the Reopen Policy through Headless Resume); then replies and threads, the answer lifecycle in the Answer Ledger, live state, delete, install with the Integration Installer, and Release Packaging. The roles, contracts and rules are in [concepts](concepts.md), and what each component must provide is in the [agent-host](bindings/agent-host/README.md) and [platform](bindings/platform/README.md) component contracts. The rest of the page is as built, on today's bindings.

## Publish, Answer, Delivery

An answer reaches the Agent Session in one of three ways: In-Turn Delivery while a turn runs, a Wake while the session is open but idle, or an unattended reopen while it is closed (below). Each path is claim, write, then ack ([rules](concepts.md#rules-that-hold-everywhere), [flows](concepts.md#flows)).

This shows the two ways an answer reaches an open session; the third, for a closed session, is under Unattended Reopen.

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

1. **Publish.** `agent-office publish` sends the id, type, title, data, optional starting state, the session (`--session` or `CLAUDE_CODE_SESSION_ID`), the current folder and the records folder (`records_dir`, Claude Code's config dir) to `POST /pages` ([cli/publish.rs](../../crates/agent-office/src/cli/publish.rs)). `Store::publish` checks everything first, then in one transaction creates the page or its next version, prunes versions beyond 10, clears a question page's `status`, `result` and `closed`, records the session, and queues `page_changed` ([pages.rs](../../crates/ao-core/src/pages.rs)). Publishing an id another session owns takes the page over, with its held answers, unless that session has an open run. The CLI prints the page's link from `service.json`, never a pairing code.
2. **Notify.** The notifier task hears the event, waits 500 ms for more, reads Waiting on You, and posts one notification per page that wasn't waiting before (`spawn_notifier` in [notify.rs](../../crates/agent-office/src/service/notify.rs)).
3. **Show.** The browser's live views re-read on the event ([live.ts](../../web/src/live.ts)). The owner's choices are staged in local storage until one Submit sends them together ([staged.ts](../../web/src/answer/staged.ts)); staged work carries over to a new version where the same item still exists ([carry.ts](../../web/src/answer/carry.ts)).
4. **Answer.** The outbox posts `{version, kind, client_id, data}` to `POST /api/pages/{id}/answers` and retries network errors and 5xx with the same client id ([outbox.ts](../../web/src/answer/outbox.ts)). `Store::submit_answer` checks, in order: the client id (a resend returns the same answer), size limits, the version (an `answer` must be for the current version, so a stale one is refused with `stale_version`), and the shape, with, for a message naming `thread` (a reply-back), that thread: a person-made message or comment on the same page that names no thread itself and has at least one reply ([replies.rs](../../crates/ao-core/src/replies.rs)). It stamps the time, records `on_requested`, stores it as `held` and queues `answer_changed` ([answers.rs](../../crates/ao-core/src/answers.rs)). Only the browser route makes person-made answers; `agent-office answer` on the socket never does ([browser_api.rs](../../crates/agent-office/src/service/browser_api.rs)).
5. **Wake.** When the session is open but idle, a running wait hears that one of its session's answers became held and exits, and the Agent Host wakes the Agent. A wait never claims, so it can't race In-Turn Delivery. Today's binding is below.
6. **Take.** Every delivery, by `take` or by In-Turn Delivery, is claim, write, ack: a crash between the write and the ack delivers the answer again once its lease ends, so it is never lost. `agent-office take` claims up to its limit, prints one JSON line per answer, flushes, then acks. If the write fails the claims are released; while a write is blocked they are renewed every 10 s (`claim_write_ack` in [take.rs](../../crates/agent-office/src/cli/take.rs)).
7. **In-turn delivery.** While a turn runs, the Host Integration delivers held answers at each Lifecycle Signal by the same claim, write, ack, and only to the session's main Agent. Today's binding is below.
8. **Reply.** The agent sets `status` when it starts and `result` plus `closed: true` when done, with `agent-office state` (see Live State Patch). A closed page leaves Waiting on You. To answer a person's message or report comment in place, it replies in that message's thread (see [Replies](#replies)).

### Today's Binding

**Wake.** A background `agent-office wait` hears that one of its session's answers became held, reads the count from `GET /answers/held`, prints `{"held": n}` and exits; Claude Code then wakes the agent ([cli/wait.rs](../../crates/agent-office/src/cli/wait.rs), [decision 0001](../decisions/0001-wake-idle-session.md)). `wait` never claims, so it can't race the hooks.

**Hooks.** `agent-office hook <event>` reads the hook's stdin and sends the session's lifecycle signal to `POST /signals`: `start`, `prompt`, `step`, or for Stop `stop_delivered` or `stop_idle`, with the folder, `records_dir` and `PATH`. A SessionStart after compaction adds `keep_turn: true`, which records the signal and leaves the turn as it was ([host/claude_code/hook.rs](../../crates/agent-office/src/host/claude_code/hook.rs), `record_signal` in [sessions.rs](../../crates/ao-core/src/sessions.rs)):

- **SessionStart** reminds the agent to keep a background `wait` when the session owns pages or holds answers.
- **UserPromptSubmit** and **PostToolUse** deliver up to 8 held answers as extra context, within 9,000 UTF-16 units, using the same `claim_write_ack`.
- **Stop** delivers held answers by blocking the stop with them as the reason, adding a line to restart the wait. With nothing held, if the session owns pages and has no wait connected, it blocks once to tell the agent to start one (rechecking after 500 ms). If the turn already continued once for a Stop hook, it lets it end.
- A subagent's hooks send their signal and deliver nothing; answers go to the main agent.
- Every hook exits 0, even on error, and gives up before writing after 6 s, under the plugin's 10 s timeout.

## Replies

An agent answers a person's message, or a person's comment on a report, in place with a reply, and the owner can reply back. A reply is not an answer: it is never held, claimed or delivered, and it doesn't count toward Waiting on You or a reopen. Requirements: [answers](../../openspec/specs/answers/spec.md), [agent-socket-api](../../openspec/specs/agent-socket-api/spec.md), [browser-ui](../../openspec/specs/browser-ui/spec.md) and [live-updates](../../openspec/specs/live-updates/spec.md); the decisions are in [`add-message-replies`](../../openspec/changes/archive/2026-12-10-add-message-replies/design.md).

- **Reply.** `agent-office reply <page> --to <answer-id> --text <file|-> [--client-id X] [--session S]` reads the text as UTF-8, drops the line breaks at its end, and posts `{session, to, client_id, text}` to `POST /pages/{id}/replies` ([cli/reply.rs](../../crates/agent-office/src/cli/reply.rs)). `Store::reply` checks, in order: the client id (a resend with the same session, target and text returns the same reply; other content is `client_id_reused`), the page and that the session owns it, the text (1 to 4,000 characters, not only white space), and the target: a person's message on the page, or a person's comment on a report ([replies.rs](../../crates/ao-core/src/replies.rs)). A reply to a reply-back joins the reply-back's thread. It stores the reply and queues `reply_added`; the CLI prints `{"id", "thread"}`. The log carries the route, page id and reply id, never the text.
- **Reply back.** The owner's reply-back is a `message` whose `data` names the thread (`{text, thread}`), sent and delivered like any message (step 4 above checks the thread). The agent sees `thread` in its take or hook line, and replies to the reply-back's own `id` to stay in the thread.
- **Read a thread.** `agent-office thread <page> <answer-id> [--session S]` calls `GET /pages/{id}/threads/{answer}?session=` and prints one JSON line per entry, in thread order: `{"id", "kind", "by_person", "made_ms", "text"}`, plus `to` on a reply and `anchor` on a comment ([cli/thread.rs](../../crates/agent-office/src/cli/thread.rs)). The answer may be the thread's first entry or a reply-back in it. `Store::read_thread` only reads: no status, no client id, no claim and no event. The log carries the route, page id and entry count.
- **Who listens.** `reply_added` carries ids only. Only an open page view acts on it: it reads its page again, and `GET /api/pages/{id}` lists the page's replies as `replies: [{id, to, thread, text, made_ms}]` in stored order, read in the same store call as the page and its answers, with no client id or session id ([browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), [live.ts](../../web/src/live.ts)). Everything else ignores it, including the page list, `wait`, the notifier and the reopen runner ([runtime.md](runtime.md#live-updates)).
- **Show.** The page view groups answers and replies into threads: each thread's first entry, then its replies and reply-backs in time order, the owner's first on a tie ([threads.ts](../../web/src/answer/threads.ts)). Agent reply text goes through the same Markdown component as summaries, never as HTML ([AnswerList.vue](../../web/src/answer/AnswerList.vue)). A thread's Reply sets the Replying To chip on the message box, whose next message carries `{text, thread}` ([MessageBox.vue](../../web/src/answer/MessageBox.vue)). A reply that arrives out of view raises the reply pill instead of moving the screen: an `IntersectionObserver` over the reply rows decides what is in view, and only Show scrolls to the thread and focuses it ([replyNotes.ts](../../web/src/answer/replyNotes.ts), [ReplyPill.vue](../../web/src/answer/ReplyPill.vue), [PageView.vue](../../web/src/views/PageView.vue)).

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
  Taken --> [*]: pruned 7 days after, unless it keeps the page off Waiting on You; thread entries kept until page delete
  SetAside --> [*]: pruned 7 days after; thread entries kept until page delete
```

- **Claim** (`claim`, `claim_in` in [answers.rs](../../crates/ao-core/src/answers.rs)) takes held answers in `seq` order and gives each its own random token. While the session has an open run, only answers eligible for that run are claimed, and none once Stop has landed on it.
- **Renew, ack and release** work only with the current token; anything else is `lease_lost` (`fenced_one`). Acking a taken answer again with its own token succeeds and changes nothing.
- **Lease expiry** returns claimed answers to held every 5 s, except ones an open run lists (`expire_leases`).
- **Set aside** happens only through Stop or a run's failure cap (`stop_session`, `finish_failed_run` in [runs.rs](../../crates/ao-core/src/runs.rs)). A set-aside answer is kept, never delivered again.
- **Thread entries** are never pruned, whatever their status or age: a message or comment that an agent's reply names as its thread, and every reply-back message. Replies point at them, and replies are never pruned, so both go only when their page is deleted (`prune` in [answers.rs](../../crates/ao-core/src/answers.rs), [storage.md](storage.md#retention)).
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
  B->>S: person-made answer on a version that asked for reopen
  S-->>R: answer_changed, held
  R->>S: run_candidates
  R->>R: settle 3 s, gap 5 min, free slot, folder, claude found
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

**Two keys.** The agent asks with `publish --request-unattended`, which marks only that version; any later publish without it withdraws the request ([cli/publish.rs](../../crates/agent-office/src/cli/publish.rs), [pages.rs](../../crates/ao-core/src/pages.rs)). The owner turns on one global setting in Settings, and only a native macOS dialog's Turn On button can do that (`set_unattended` in [browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), [dialog.rs](../../crates/agent-office/src/service/dialog.rs)).

**Eligible answers** (`eligible_sql` in [answers.rs](../../crates/ao-core/src/answers.rs)): the page's current version asked for reopen; the answer was made on that version while it asked; a person made it; it was made after the setting was last turned on, and after the page's last Stop.

**Candidates** (`run_candidates` in [runs.rs](../../crates/ao-core/src/runs.rs)): the setting is on, the session has sent at least one lifecycle signal, it has no open run, and it holds an eligible answer.

**Guards, in order** ([runner.rs](../../crates/agent-office/src/service/runner.rs)). Guards 5 to 7 ask the agent host through `AgentHost`; today's answers come from the Claude Code binding ([resume.rs](../../crates/agent-office/src/host/claude_code/resume.rs), [liveness.rs](../../crates/agent-office/src/host/claude_code/liveness.rs)). The code a guard logs when it holds a run back is in brackets.

1. The newest eligible answer is at least 3 s old (`settle`).
2. The session's last run started at least 5 minutes ago (`gap`).
3. Fewer than 2 runs are open (`slots`).
4. The recorded folder is a directory (`no_folder`).
5. The host's resume program is found (`no_program`): `claude` on the session's signal-reported `PATH`, then `~/.local/bin`, `/opt/homebrew/bin` and `/usr/local/bin`.
6. No host process holds the session: no Claude Code session file under `<records_dir>/sessions/` names it with a live process (`live`, or `live_unknown_file` for a file of an unknown shape). Resuming a session that is still open forks its transcript ([decision 0001](../decisions/0001-wake-idle-session.md)), so anything unreadable counts as live, and a missing `sessions` folder holds the run back too (`no_session_records`).
7. Its transcript under `<records_dir>/projects/` exists (`no_transcript`) and hasn't changed for 20 s (`quiet`).

Then `open_run` checks the limits again and claims up to 8 answers in the same transaction, listing them on the run ([runs.rs](../../crates/ao-core/src/runs.rs)). A guard that holds back sets a recheck: 5 s for timing guards, 30 s for ones that wait on the outside world.

**The run.** `claude --resume <id> --print --permission-mode dontAsk --allowedTools Bash(agent-office:*)`, in the recorded folder, in its own process group, with the signal-reported `PATH`, and with `CLAUDE_CONFIG_DIR` set to the session's `records_dir` unless that is `~/.claude`. The binding builds the program, arguments and environment (`resume_command` in [resume.rs](../../crates/agent-office/src/host/claude_code/resume.rs)); the runner adds the folder, the process group and stdin. Stdin gets a fixed note (Agent Office reopened this; nobody is watching; do what the answers ask, show the result on the page, leave outside writes for the owner, don't start a wait), a cut-off note if the last run was cut off, then the answers in the hooks' delivery format (`NOTE`, `run_input`). Inside the run the hooks never ask for a wait: Claude Code sets `CLAUDE_CODE_SESSION_ATTENDED=0` in `--print` mode, and the session has an open run (`unattended` in [env.rs](../../crates/agent-office/src/host/claude_code/env.rs), `stop` in [hook.rs](../../crates/agent-office/src/host/claude_code/hook.rs)).

**How it ends** (`finish_step` in [runner.rs](../../crates/agent-office/src/service/runner.rs)): Stop wins, as `stopped`. Then the 15-minute cap, as `timed-out`, whatever the exit code. Exit 0 acks the answers, as `done`, or `ack-lost` if an ack was refused. Any other exit is `failed`. A failed or timed-out run releases its answers, or sets one aside once it has been in 3 such runs. A service restart closes open runs as `service-restarted`, which doesn't count as a failure.

**Stop.** The page's Stop button calls `POST /api/pages/{id}/stop`, which stops the open run of the page's owner session. In one transaction it records the Stop time on the session's pages and the run, and sets aside the run's claimed answers and the held or claimed answers on its pages made up to now; the runner then ends the process group (`stop_session` in [runs.rs](../../crates/ao-core/src/runs.rs), `stop_run` in [runner.rs](../../crates/agent-office/src/service/runner.rs)). Requirements: [unattended-reopen spec](../../openspec/specs/unattended-reopen/spec.md).

## Live State Patch

`agent-office state <id> --patch <file|-> [--if-revision N]` sends a JSON merge patch to `PATCH /pages/{id}/state` ([cli/state.rs](../../crates/agent-office/src/cli/state.rs)). `Store::patch_state` applies it, refuses with `revision_mismatch` if `--if-revision` isn't current, refuses any result that breaks the type's state shape (writing nothing), bumps the revision and queues `page_changed` ([pages.rs](../../crates/ao-core/src/pages.rs)). Browsers re-read the page. A new version of a question page or report clears `status`, `result` and `closed`; publishing a `checks` or `work` page never touches its state.

## Delete

- **By an agent:** `agent-office delete <id> [--force]` calls `DELETE /pages/{id}` on the socket ([cli/delete.rs](../../crates/agent-office/src/cli/delete.rs)). Only the owning session may delete; a work page needs `--force`; any held or claimed answer refuses it.
- **By the owner:** `DELETE /api/pages/{id}` with the held count the confirm step showed ([browser_api.rs](../../crates/agent-office/src/service/browser_api.rs), [deletePage.ts](../../web/src/pages/deletePage.ts)). Any page may go, a work page included. Held answers are discarded only if the count still matches; a claimed answer refuses it.

Either way `delete_page` removes the page, its versions, state, replies and answers in one transaction, records the id and last version in `deleted_pages`, and sends one `page_deleted` ([pages.rs](../../crates/ao-core/src/pages.rs)).

## Install and Upgrade

`agent-office service install` runs from the binary to install, usually one unpacked from a release (`install` in [launchd.rs](../../crates/agent-office/src/launchd.rs)):

1. Copy itself to `<home>/bin/agent-office` (temp file, then rename, so a running binary is never overwritten in place).
2. Link `~/.local/bin/agent-office` to it, unless something else is there; warn if `~/.local/bin` isn't on `PATH`, since the hooks run the bare name.
3. Copy `../notifier/AgentOfficeNotifier.app` from beside the binary into the home and have LaunchServices register it again; a missing or failed copy only warns.
4. Write the embedded plugin to `<home>/claude-plugin/`, building it beside the old copy and swapping the two in one step (`host::write_integration`, which calls `write` in [plugin.rs](../../crates/agent-office/src/host/claude_code/plugin.rs)).
5. Write the plist, boot out any loaded service, wait up to 5 s for it to go, and bootstrap the new one, retrying while launchd is still busy.
6. Once the service has started, run `claude plugin marketplace update agent-office` and `claude plugin update agent-office@agent-office --scope user`; failures only warn (`host::refresh_integration`, which calls `refresh` in [plugin.rs](../../crates/agent-office/src/host/claude_code/plugin.rs)).

An upgrade by hand is the same command from a newer binary. The new service applies any pending migrations when it opens the database, writing a `.pre-v<N>` copy first if one rebuilds a table ([storage.md](storage.md)). The owner's steps are in [operations.md](../operations.md#upgrade). Requirements: [service-lifecycle spec](../../openspec/specs/service-lifecycle/spec.md), [claude-code-plugin spec](../../openspec/specs/claude-code-plugin/spec.md).

### Self-Update

The service checks the update feed 2 minutes after it starts, then every 6 hours of awake time (the timer doesn't run while the Mac sleeps), and when asked (`agent-office update --check`, or the browser API's check route). A check downloads `<channel>.json` and its `.minisig` from the `update-feed` release over HTTPS, verifies the signature against the keys built into the binary before reading the manifest, then checks the manifest's fields and records what it found; a 404 means nothing is published on that channel yet. Errors (`fetch_failed`, `bad_signature`, `bad_response`) go in `last_error` and never fail the check's route ([update/check.rs](../../crates/agent-office/src/update/check.rs), [update/manifest.rs](../../crates/agent-office/src/update/manifest.rs)). In `notify` mode a newly found version posts "Update available" once.

An install starts from `agent-office update`, the browser API's install route, or, in `auto` mode, the automatic loop once the quiet-moment gate passes (`auto` mode, a release available and not held back, not a dev build, running as the installed binary, no unattended run open, no person-made answer for 10 minutes; [update/auto.rs](../../crates/agent-office/src/update/auto.rs)). With the service running, every install runs in the service, in a task of its own, so a caller that gives up doesn't stop it ([update/install.rs](../../crates/agent-office/src/update/install.rs)):

1. **Early refusals.** Take `update.lock` without waiting (`update_running`), refuse while an unattended run is open (`run_open`), run a fresh check, and refuse when the manifest's version isn't above the installed binary's (`nothing_to_install`); when that binary reports no version, the service compares with its own. Only then is `installing` set.
2. **Download** the manifest's `url` into `<home>/updates/<version>/`, HTTPS only, within 120 s and at most the manifest's `size` (`download_failed`).
3. **Verify.** The SHA-256 matches the manifest (`checksum_mismatch`); the `tar` listing holds only files and folders under `agent-office-<version>/` with no absolute or `..` path, and the unpacked tree holds no link, no hard link and nothing outside that one folder (`bad_archive`); `codesign --verify --strict` against the pinned requirements for the binary and the notifier (`signature_mismatch`); the new binary's `--version` (`wrong_version`).
4. **Preflight.** Copy the database with `VACUUM INTO` into `<home>/updates/<version>/check/` and run the new binary's `service check` on the copy, which is removed once the check ends. A failure sets the version aside (`preflight_failed`).
5. **Record backup** to `<home>/backups/agent-office-pre-<version>.sqlite`, keeping the newest 3.
6. **Gate and hold.** Hold new unattended runs, then check again that none is open; if one is, let go and stop (`run_open`).
7. **Swap.** Put the new notifier in place and register it, write `update-state.json`, then write the new binary over `<home>/bin/agent-office` in one rename. A failure leaves the old binary in place (`swap_failed`), and the service keeps running.
8. **Restart.** Shut down as on a signal and exit 75; launchd starts the new binary. At start it records `installed` or `not_applied` from `update-state.json`, posts the after-install notice for an automatic install, and brings the plugin up to its own version.

Every install records `last_install` `{from, to, outcome, ms}`, except `update_running` and `nothing_to_install`, which install nothing and leave it as it was, and an automatic install that was refused early or stopped at the gate, which records nothing. An automatic install that ends in `preflight_failed`, `swap_failed` or `not_applied` also sets its version aside, so it isn't retried every 5 minutes; `agent-office update --to <version>` still can. Any other failure once the download has started, and a stop at the gate under the hold, holds the version back from automatic installs until the next timed check. A `to` that isn't a version is refused with 422 `invalid_data` before any of this. Nothing is rolled back.

With the service stopped, `agent-office update` does steps 1 to 5 itself, on a home with an installed service only, holding `service.lock` so no service starts under it. Before it opens the database, for an install and for `--check`, it refuses with `nothing_to_install` ("run the installed agent-office") unless it is the installed binary or reports the same version, so another build can't migrate the database under the installed service. Then it boots the LaunchAgent out, writes `update-state.json`, lets the lock go and runs the release's own `bin/agent-office service install`, which puts the new binary in place and starts it. If that install fails, it bootstraps the old plist again so the old service comes back ([cli/update.rs](../../crates/agent-office/src/cli/update.rs)). Requirements: the `self-update` spec.

## Release Pipeline

[release.yml](../../.github/workflows/release.yml) runs on a push to `main` that changes more than docs, OpenSpec files or Markdown (anything under `plugin/` counts, and so does `THIRD-PARTY-NOTICES.md`, so a notices refresh after a failed check ships), and on a pushed `vX.Y.Z` tag. It can also be started by hand (`gh workflow run release.yml`), which acts as a push to the ref chosen (without the paths filter); the guard publishes only from `main` or a `vX.Y.Z` tag. One run per ref at a time; a newer `main` push replaces a waiting one.

1. GitVersion works out the version: a prerelease (`-pre.N`) on `main`, a stable version on a tag.
2. [guard.sh](../../scripts/release/guard.sh) decides whether to publish. Among its checks, it fails if a tag doesn't match the version or isn't on `main`, if a draft release is left over, or if the version's tag or release belongs to another commit; it skips quietly if the release already exists for this commit, or if `main` carries a stable version whose tag run will publish it.
3. Install and build the web UI with pnpm, check that [THIRD-PARTY-NOTICES.md](../../THIRD-PARTY-NOTICES.md) is current ([notices.sh](../../scripts/release/notices.sh) `--check`), then `cargo build --release --locked` with `AGENT_OFFICE_VERSION` set ([build.rs](../../crates/agent-office/build.rs) embeds `web/dist` and fails a release build without it).
4. Import the signing certificate into a temporary keychain, sign the binary with identifier `local.agent-office`, and build and sign the notifier ([build.sh](../../macos/notifier/build.sh)).
5. Smoke test: `--version` matches, both signatures satisfy the pinned requirements in [macos/signing/](../../macos/signing/), and `service check` on a fresh home reports a schema equal to the migration count and integrity `ok`.
6. Pack `agent-office-<version>-aarch64-apple-darwin.tar.gz` (binary in `bin/`, the notifier in `notifier/`, `LICENSE` and the notices beside them) with a SHA-256 file, and check the unpacked copy's signatures again and its licence files against the committed ones.
7. [publish.sh](../../scripts/release/publish.sh) creates the GitHub release; [prune.sh](../../scripts/release/prune.sh) keeps the newest 20 prereleases, never touches stable ones, and looks only at tags of the form `v<version>`, so it never deletes `update-feed`. The temporary keychain is always removed.
8. The guard's `released` output is true when the release is out from this commit, published now or by an earlier run. Then a separate `feed` job runs, on a fresh runner with no build, one at a time across the repo.

No test suite runs in this workflow (see [Known Gaps](README.md#known-gaps)). Requirements: [release-delivery spec](../../openspec/specs/release-delivery/spec.md).

### The Update Feed

The `feed` job first installs a pinned minisign release, checked against the SHA-256 in [release.yml](../../.github/workflows/release.yml) before it is unpacked or run, in a step with no secret. Then it runs [feed.sh](../../scripts/release/feed.sh), the only step given the update signing secret:

1. Refuse to run unless `GITHUB_REPOSITORY` equals `AGENT_OFFICE_REPO`, the repo the build bakes in.
2. List the published releases tagged `vX.Y.Z` or `vX.Y.Z-pre.N` and pick, by semver, the newest stable one for `stable.json` and the newest of either kind for `prerelease.json`. With no stable release yet, no `stable.json` is written.
3. Download each picked tarball and write its manifest: `{schema: 1, channel, version, tag, url, asset, sha256, size, published_ms}`, with `sha256` and `size` taken from the bytes and `published_ms` from the release, so an unchanged feed rebuilds to the same bytes.
4. Skip a manifest equal to the published one whose signature still verifies. Sign the rest with `minisign -S`, the secret key in a `0600` file under the runner's temp folder that is removed on exit (and by an `always()` step).
5. Verify each new signature with `minisign -V` against the keys in [update-keys.pub](../../macos/signing/update-keys.pub), any one passing, and require a prehashed Ed25519 signature; any failure stops the job before anything is uploaded.
6. Create the `update-feed` release (a prerelease, not latest) if it is missing, then upload the changed manifests and their `.minisig` files with `--clobber`.

Re-running the workflow repairs a failed upload, since the job rebuilds both manifests from what is published.
