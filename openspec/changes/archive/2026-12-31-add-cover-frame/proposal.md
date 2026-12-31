# Add a Cover Frame

## Why

A mock-up can hold up to four pictures, such as Before and After. The first one in the list does two jobs: it is the small picture on the card, and the one the full-size view opens on. The useful picture for the card is After, so the skill tells agents to list After first. Opened, the pictures then read backwards.

The owner noticed on 12/31/2026, on the approval page of the change that lets a page change its type: pages consistently put After before Before. They guessed the cause, that the preview shows only one frame, and suggested separating the two, so that the preview shows one frame and the full-size view starts with another.

## What Changes

- **A frame can be marked as the cover:** `"cover": true` on one frame of an option or a decisions-page ask. The card shows that frame. With none marked, it shows the first, as today.
- **The full-size view still opens on the first frame,** whichever one the card shows, so you step from Before into After.
- **The card names a marked cover.** Its corner reads "After, 2 of 2" in place of "2 frames", so the view opening on another picture is no surprise. Cards with no mark still read "2 frames".
- **Refused:** a second cover in one list, a `cover` that isn't `true` or `false`, and a cover in an `image` block, whose frame buttons are already on the page.
- **Your unsent picks stay** when a new version changes only the order of an item's frames, or which one is the cover. Today a new order clears them.
- **The skill** tells agents to list frames in the order they happened and to mark the cover. Its example does the same.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `page-store`: a frame takes `cover`; at most one in a list, none in an `image` block.
- `browser-ui`: which frame a card shows and how it names it; which one the full-size view opens on; what counts as a change to an item's frames.
- `claude-code-plugin`: what the skill says about frames.

## Impact

- **Code:** `crates/ao-core/src/shapes.rs`; in `web/src/`: `pages/shapes.ts`, `pages/defaults.ts`, `mockups/MockupThumb.vue`, `mockups/mockups.css`, `answer/staged.ts`, `answer/carry.ts`, `views/PageView.vue`.
- **Skill:** `plugin/skills/agent-office/SKILL.md`, the Mock-Ups section and the `image` row of the Block Pages table.
- **Docs:** `DESIGN.md`, `docs/guide.md`, `docs/roadmap.md`, `docs/decisions/README.md`, and the notes of the release that carries it.
- No migration, no new dependency, no route or event change, and no sensitive path.
- **Depends on** [Let a Page Change Its Type](https://github.com/jedibatman/agent-office/pull/55), which changes the same files. This is built on top of it once it is merged.
