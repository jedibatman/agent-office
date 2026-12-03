# Proposal: Add Wake Spike (M0)

## Why

agent-office holds answers until the asking Claude Code session takes them. Hooks cover a busy session and your next message, but how a held answer reaches an **idle session that is still open** is not decided (design doc, "Delivery to Claude Code"). M3 can't be planned at task level until this is settled, so M0 is a throwaway spike that tests the candidates against real sessions and records a decision.

## What Changes

- A throwaway spike in `spikes/m0-wake/` tests three wake options, (a) a mod, (b) a background `wait`, (c) channels, in the desktop app's Code tab first, then the terminal CLI.
- It also records how hooks and session ids behave in both places, and whether resuming an app-owned session from the CLI clashes with the app.
- It writes the decision record `docs/decisions/0001-wake-idle-session.md`, then updates M3 and the design doc's "Delivery to Claude Code" section.
- The spike folder is deleted in the same commit as the decision. No product code ships from this change.

## Capabilities

### New Capabilities

- `session-wake`: how a held answer reaches an idle Claude Code session that is still open, and what happens when no wake mechanism qualifies.

### Modified Capabilities

None.

## Honesty Note

The `session-wake` requirements describe what agent-office must do once **M3** implements them. This change does not implement them. It de-risks them: it proves which mechanism (or the fallback) can meet them and records the evidence. This change is archived together with M3 (`add-claude-code-plugin`), which delivers them, not on its own. The spec words the wake and the fallback conditionally on decision record 0001; before archive, the requirement for the branch not chosen is deleted.

## Impact

- **New files:** `spikes/m0-wake/` (temporary, deleted at the end) and `docs/decisions/0001-wake-idle-session.md`.
- **Updated docs:** M3 in `docs/roadmap.md`, and the "Delivery to Claude Code" section of `docs/specs/2026-12-03-agent-office-design.md`.
- **Dependencies:** none on M1. Uses a throwaway Claude Code plugin and, for option (a), the `plugin-authoring` skill.
- **Unblocks:** the M3 task plan.
