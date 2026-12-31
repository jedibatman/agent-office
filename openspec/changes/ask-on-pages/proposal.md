# Keep Questions on Pages

## Why

The owner wants agents to ask on agent-office pages, where a question keeps its background, its options and its reasons, and waits until it is answered. Agents still ask in chat. On 12/31/2026 one did so through the desktop app's end-of-turn box, although the owner's own instructions say not to, and the owner asked: "why are you asking me here?"

A written rule is easy to forget at the end of a long turn. The owner picked a check instead, and asked that it be "directly tied to a setting for agent-office and which can be toggled from there rather than something global or standalone".

## What Changes

- **A setting, Keep Questions on Pages,** off until the owner turns it on, switched from the Agent Office menu and shown in Settings.
- **While it is on, two tools can't ask:** Claude Code's question cards, and the question and buttons in the desktop app's end-of-turn box. The agent is told to use a page. The box's recap still works.
- **When agent-office can't be reached,** nothing is refused, so an agent can always ask somewhere.
- **At the start of a session** the agent is told the setting is on, if the owner picks that in Q1.

It can't stop a question typed in an ordinary chat message: no hook sees one before it shows.

## Impact

- Store (one migration), socket and browser routes, the Claude Code hooks, the plugin and skill, the Settings view, the menu bar app, docs.
- No change for other agent hosts. The agent-host contract gains an optional item.
