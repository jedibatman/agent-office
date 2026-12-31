# Hand Over Pages

Status: a proposal with open questions. No design, specs or tasks yet.

## Why

The owner's Claude subscription ends on 1/13/2027, with open pages from many Claude Code sessions. After that no Claude Code session can act on them. A Codex session has to pick them up, and today it can't do that properly:

- **It can take a page, but blind.** Publishing a page under the same id takes it over, with its held answers, whichever app the session runs in. But no `agent-office` command prints a page, so the new session can't see what it is replacing. The service already gives a page's data and live state on the agents' socket (`GET /pages/{id}`); only the command is missing.
- **It can't read the threads** until it owns the page.
- **It can't see an answer that was already taken.** If the old session took a Submit and stopped before acting on it, the page looks answered and nobody will act.
- **Taking over by publishing makes a new version.** The page asks afresh, choices the owner hasn't sent may be cleared, and the last Submit is no longer kept for good.
- **It doesn't know what an answer was meant to cause.** That was only in the old conversation.

**Goal:** the owner hands an open page to a session in either app, and that session can act on it with none of the history.

**Size.** One owner, a few dozen pages, once now and seldom later. Anything that only pays off with frequent moves is out.

**When.** Right after `add-codex-answers-and-waking`, and before 1/13/2027. The part that Claude Code sessions have to do, the notes, must happen while they still run.

## What Changes

- **`agent-office show <page>`** prints everything a new session needs: the type, title, version, data, live state, threads, the folder the work is in, how many answers are held, and the person's last Submit with whether it was taken and what the page says was done about it. It reads only, and any session may run it.
- **`agent-office take-over <page>`** makes the calling session the owner, with no new version. Held answers follow, as they do today. It is always asked for by page id. The service never guesses from a folder, because two sessions often share one, and handing a decision to the wrong agent is worse than waiting. It is refused while the old session has an unattended run open, as a take-over by publishing is today.
- **A control on the page, "Hand to Another Session".** It copies a short text to paste into a new chat in either app. The text names the page and the two commands. It holds no page content.
- **A carry-on note.** One or two sentences from the agent about what each answer should cause, kept with the page and printed by `show`. The skill asks for one when a page is published, and asks sessions with open pages to add one before 1/13/2027.

## What It Isn't

- **No topics or projects that own pages.** See D12 in [`serve-several-agent-hosts`](../serve-several-agent-hosts/design.md).
- **No starting of sessions.** The owner opens the new chat. Starting one would need the permissions question that unattended reopen in Codex has, for a step that takes the owner a few seconds.
- **No moving of conversations.** Codex can import Claude Code chats itself. Whether an imported chat keeps its id isn't documented, so this doesn't rely on it.

## Open Questions

1. **Can the owner hand over all of one session's pages at once?** *Leaning: yes, in the text only.* The copied text would list every open page of that session, and the agent runs the two commands for each. A few dozen pages from many sessions would otherwise mean a few dozen pastes. It costs a longer text and one more choice on the control. If most sessions turn out to own one open page, leave it out. Count them first.
2. **Where does the note live?** *Leaning: in the page's live state.* An agent can then add it to a page that is already open without publishing a new version, which would ask the question afresh. The cost is a new key that every page type accepts, and that a new version must decide whether to keep or clear. If notes should differ from one question to the next, they belong in the page's data.
3. **Does the owner see the note?** *Leaning: yes, small, on the page.* It says what their answer will set off, which they may want to correct. It costs some room on every page. If the notes come out written for agents and not for the owner, show them only in `show`.
4. **What happens to a Submit that was taken and not acted on?** *Leaning: `show` prints it and the new agent decides, after checking what was already done.* Giving it out again by itself could do the work twice, a push for example. The cost is that it relies on the agent reading the output. If `show` can't tell "acted on" from "not" well enough from the page's status and result, ask the owner on the page.
5. **What about an answer the old session has claimed but not yet taken?** *Leaning: as today.* The old session's ack still counts, and otherwise the answer goes back to held under the new owner within 30 seconds.
6. **Can the old session take the page back by publishing again?** Today it can, without a word. *Leaning: leave it.* After 1/13/2027 the old sessions don't run. If pages move between live sessions more often, a publish from a former owner should be refused.
7. **How does a long page fit what Codex shows?** Page data can be 512 KB, and Codex shows an agent far less of a command's output. *Leaning: the same rule as `take`: over the limit, refuse and say to write to a file.* Reading loses nothing, so a refusal costs one repeat.
8. **Is the Work Status board handed over too?** Any session can patch its rows today, so probably nothing is needed. Check before the design.

## If Time Runs Short

`show` alone covers the worst of it. A Codex session could read the page, then take it over by publishing, at the cost of a new version. So build `show` first, then the note, then `take-over`, then the control. The note comes second because it is the only part that needs the Claude Code sessions, and they stop on 1/13/2027.

## Capabilities

To be written with the design. Expected: `cli`, `agent-socket-api`, `page-store`, `browser-ui`, `claude-code-plugin` and `codex-plugin`.

## Impact

- `crates/agent-office`: two commands, one route for the take-over, and a wider page read.
- `crates/ao-core`: the take-over without a new version, the last Submit in a page read, and the note's shape. No migration expected.
- `web/`: one control, and the note if the owner sees it.
- The shared skill and the Codex section: how to hand over and how to pick up.
- Review tier: at least T2. T3 for the skill's text.
