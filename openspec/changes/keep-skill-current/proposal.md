## Why

On 12/29/2026, a few hours after 0.2.0 was installed, an agent pulled a page back for peer review by closing it, though 0.2.0 has a Rewriting state for a page that isn't ready to answer. Two things were wrong:

- **The agent had the old skill.** Its conversation had loaded the skill the day before. Claude Code keeps the text a conversation loaded, and puts that text back after a compaction (versions up to 2.1.354 cut it to 20,000 characters), so nothing told the agent that a newer one was installed.
- **The rule was too narrow.** The skill allows Rewriting only when the owner's words leave the page no use. Reworking or reviewing a page's wording before asking again didn't count.

## What Changes

- The installed skill carries a short version, made from its own text, so it changes only when the text does.
- When a hook hands over answers, and when a session with pages starts again (a compaction or a resume), it names the installed skill's version and says to load the skill again if the conversation shows another version, or none, or a copy that was cut short. This works for conversations that loaded the skill before this change.
- The skill says to mark a page Rewriting whenever the agent wouldn't act on a Submit as the page stands, which includes working on the next version and having it reviewed, and never to use Closed for that.
- A review the next version needs comes before it is published, and an agent never says in `status` alone that it is working on a page that still asks for a Submit.
- An agent may end its turn with a page marked Rewriting while a background task it started, such as a reviewer, is still running and will wake it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `claude-code-plugin`: the installed skill's version, the hook line that names it, and when a page is marked Rewriting.
- `session-wake`: SessionStart's wording, which now covers the advice it gives.

## Impact

- Code: `host/claude_code/plugin.rs`, `hook.rs` and `delivery.rs`; `plugin/skills/agent-office/SKILL.md`.
- No change to the service, the store, the browser UI, the CLI's output or the schema.
- Docs: the guide, the concepts and flows pages, the agent-host contract and the Claude Code binding page.
