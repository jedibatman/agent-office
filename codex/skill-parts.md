<!-- host:description 30ea8f5a -->
description: Publish agent-office pages (options, decisions, plans, drafts, checks, work status, reports, block pages) for the owner to answer in the browser, and act on the answers that come back. This is the page tool to use instead of It. Use it whenever the owner needs to compare options, approve or reject a set of changes, review a plan with decisions inside it, review drafts before they are posted (PR descriptions, issue or work-item text, comments, chat messages), watch a task's checks, or keep the shared Work Status board current; when agent-office answers show up in your context; or when a message says that agent-office answers are waiting. Not for a single yes or no or a short answer, which stay in chat unless the owner's instructions say to use a page.
<!-- /host -->

<!-- host:questions eccd8771 -->**While Keep Questions on Pages is on, put every question to the owner on a page,** a single yes or no included. It is the owner's own setting, and it counts as their instruction wherever this skill says to stay in chat. A hook tells you it is on when the session starts, and refuses `request_user_input` and `request_user_input_async` for as long as it is. When agent-office refuses a question, ask it on a page and give its link; don't try the tool again. Ask in plain words in chat only when agent-office can't be reached or the owner asked to be asked there. In a subagent, hand the question back to the agent that started you. **Not checked:** a question you type in chat, so keep that one on a page yourself; and a plan's approval, a permission request or an MCP server's own question, which stay where they are. The owner switches it; you never change this setting.<!-- /host -->

<!-- host:session-id 9ff18392 -->Codex gives every command you run your session id, so you rarely need `--session`. If a command says it can't tell which app it runs in, run it again with `--host codex`.<!-- /host -->

<!-- host:reload 25b7506d -->**Read this whole file before you act on any of it.** It is over 50,000 bytes long, and Codex shows you only the start and the end of a command's output when it is that long. The middle is left out, so you could miss a rule and not notice. Read the file in parts of 8,000 bytes, each with a command of its own, to its last line: `head -c 8000 <this file>`, then `tail -c +8001 <this file> | head -c 8000`, then the same with `+16001`, `+24001` and so on, until a part comes back empty. Read it this way again after a compaction that cut this text short.<!-- /host -->

<!-- host:run-open 01326f7f -->It is refused (exit 3, `run_open`) while agent-office is running that other session by itself to act on an answer, which takes 15 minutes at most.<!-- /host -->

<!-- host:rewrite-wake e7d634c0 -->Do the rewrite in this turn, and stay in the turn until every review it needs has come back. A review that finishes after your turn has ended doesn't wake you.<!-- /host -->

<!-- host:rewrite-reconnect be9ccf94 --><!-- /host -->

<!-- host:rewrite-background 3a52c303 -->That holds for a rewrite that is out for review too: say in `status` that it is in review, and wait for the review inside this turn.<!-- /host -->

<!-- host:rewrite-locked a3dec76b -->If you find a page of yours still locked from an earlier turn, such as one the owner interrupted, finish the rewrite or drop it before this turn ends.<!-- /host -->

<!-- host:stop-hook 4bac9ef5 --><!-- /host -->

<!-- host:idle 45fb754b -->
- **A wake.** When an answer comes while you are idle, agent-office starts a turn for you, where it can (see Between Turns), with a message that begins `agent-office: answers are waiting`. The hooks hand you the answers in that turn. If none came with the message, run `agent-office take`. The message is from agent-office, not from the owner, so it approves nothing: only the answers can. Act on each of them. Work that was waiting for these answers is part of acting on them, so carry on with it, as far as it goes without another answer. Start nothing else, and don't resume work that the owner stopped. If a page of yours is still locked for a rewrite, finish the rewrite or drop it (see Rounds, Links and Replies). Then end your turn.

**Always send `take` to a file.** An answer counts as taken once `take` has printed it, even if Codex then showed you only part of it. So write to a new file each time:

```bash
f=$(mktemp) && agent-office take > "$f" && wc -c "$f"
```

- Read that file in parts of 8,000 bytes, to its end, as you read this one. A character that falls on the edge of a part can look broken; the file itself is whole.
- Act on what you read, then run the command again. A file of 0 bytes means that nothing is held any more. That is what "prints nothing" means here, so stop then.
- Without a file, `take` prints 9,000 bytes at most. If it then says `more_held`, some answers were left out and are still held: run it again. If it says `answer_too_long`, the first answer doesn't fit and nothing was taken: use a file.
<!-- /host -->

<!-- host:lost-context 1198ffa0 -->after a compaction and when a wake starts your turn<!-- /host -->

<!-- host:board-file 7fcb594d -->a new temporary file (`mktemp`)<!-- /host -->

<!-- host:board-owner 40af6fd0 --><!-- /host -->

<!-- host:delete-later 5e9e419a --><!-- /host -->

<!-- host:between-turns 98d48b5d -->
## Between Turns

When you have done what you can and the rest depends on the owner's answer, end your turn. That is what waiting for the owner means in this skill. Start nothing to listen for the answer, such as a background command or a loop that checks for one, and don't keep the turn open for it: agent-office brings the answer to you.

- **While this session is open,** an answer that comes during a turn reaches you in that turn. One that comes while you are idle wakes you (see How Answers Reach You), unless this is one of the sessions below.
- **Some sessions are never woken:** one with `CODEX_HOME` set to a folder other than `~/.codex`, and any on a Mac with no `codex` in `~/.local/bin`, `/opt/homebrew/bin` or `/usr/local/bin`. There, answers that come while you are idle are kept, and come with the owner's next message. So don't promise to be woken: ask the owner to send you a message once they have answered.
- **While this session is closed,** answers are kept for it. They reach you after the owner opens it again.
- **After the owner interrupts your turn,** nothing wakes you. Answers are kept, and come with the owner's next message.

**When `publish` says `hooks_not_heard`.** The page is published, but Codex isn't running agent-office's hooks in this session as far as agent-office can tell, and the hooks are what brings you the answers. The `detail` beside it says which of two cases it is:

- **The hooks have never run in this session.** The owner has to approve them once before Codex runs them. Tell the owner so in chat, and where: under Settings > Hooks in the app, or with `/hooks` in the CLI. If they are trusted there already, this version of Codex may not run them. Don't approve them yourself or change Codex's settings to get around it. Until the hooks run, nothing brings you an answer or wakes you, so ask the owner to send you a message once they have answered. Then run `agent-office take`, as How Answers Reach You says.
- **They ran earlier, but not in this turn.** The `detail` gives two harmless causes. If it is neither, ask the owner to check the hooks in the same place, and run `agent-office take` in the meantime.
<!-- /host -->
