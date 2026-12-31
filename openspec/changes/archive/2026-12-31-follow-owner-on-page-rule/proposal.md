## Why

The owner wants questions that wait on them on a page, a single yes or no included (12/30/2026), and their own instructions say so. The skill still tells agents to keep a single yes or no in chat. The owner's instructions should win, but an agent that reads two opposite rules can follow the wrong one.

## What Changes

- **The owner's instructions decide.** The skill keeps "stay in chat for a single yes or no, a short factual question, or news that needs no answer" as its default, and adds "unless the owner's instructions say to use a page". The skill's description says the same.

Taking the chat rule out was considered. It stays because it is a sensible default for anyone whose instructions say nothing about it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `claude-code-plugin`: Skill Says When to Use a Page.

## Impact

- **Skill:** `plugin/skills/agent-office/SKILL.md`, one line and the description.
- **Tests:** `crates/agent-office/tests/plugin_files.rs`.
- **Docs:** `docs/roadmap.md`, at archive.
- No service, CLI, UI or schema change.
