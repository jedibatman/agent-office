# Require a Reason for Every Recommendation

## Why

The owner keeps having to ask agents why they recommend an option: at least 12 times between 12/10 and 12/30/2026, in five project folders. An option can be marked `recommended`, but it has no field for the reason, the skill never asks for one, and the skill's own examples recommend without one. Reminders saved as notes reach only the sessions that load that folder's notes, and one session that had read its note still wrote one-line fragments.

A rough word match over 516 recommended questions from past sessions found a stated reason in 32 of 320 outside this repo. Proposed changes on decisions pages, which do have a `reason` field, carried one in 161 of 210.

## What Changes

- An option takes a `why`: the reason it is recommended, in light Markdown.
- **BREAKING:** `agent-office publish` refuses a page with a recommended option that has no `why`. The refusal says what to write.
- The option's card shows the reason under "Why I Recommend This", and you can comment on it.
- The skill says what a good reason holds, and its examples show it.

Pages published before the change stay as they are and can still be answered.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `page-store`: the option's `why`, and the check at publish.
- `agent-socket-api`: the `missing_why` and `stray_why` errors.
- `browser-ui`: the reason on the option card, and comments on it.
- `claude-code-plugin`: what the skill says about recommendations.

## Impact

- `crates/ao-core`: `shapes.rs`, `pages.rs`, `error.rs`, `comment_items.rs`. No migration.
- `crates/agent-office`: the error's HTTP status.
- `web/src`: the option's shape, card and comment parts.
- `plugin/skills/agent-office/`: `SKILL.md`, the two pages inside it that recommend, and five example files.
- Docs: `DESIGN.md`, `docs/guide.md`, `docs/architecture/flows.md`.
- Outside the repo: the owner's global agent instructions got the same rule for chat on 12/30/2026.
