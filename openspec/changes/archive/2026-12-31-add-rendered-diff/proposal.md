## Why

A Markdown change shows today as raw patch lines, so the owner reads asterisks, pipes and hashes and works out the result in their head. The owner asked (12/31/2026) to be able to "toggle a diff view with a rendered view... this is particularly helpful for markdown".

## What Changes

- Each Markdown file in a diff view gets a **Rendered** button beside Split, wherever diffs are drawn: diff blocks, and `diff` or `patch` fences in Markdown fields and Markdown reports. It is a toggle for that file only, and a file opens as the diff, as today.
- Rendered draws the file's hunks as one formatted document with the changes marked: removed words struck through, added words underlined, whole added and removed blocks with a tint, an edge and a `+` or `−`. With Split on, the old document is on the left and the new one on the right.
- Selecting words in Rendered offers Comment, as in the diff. The comment is stored on the patch's own text, as every diff comment is, so it shows in both views and reaches the agent with its file, side and line.
- The skill tells agents to publish Markdown diffs with the whole file as context, because Rendered can only show the lines in the patch.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `browser-ui`: the Rendered view of a diff file, how it marks changes, and comments in it.
- `visual-identity`: the change tints and the Rendered view in `DESIGN.md`.
- `claude-code-plugin`: the skill's advice on Markdown diffs.

## Impact

- **Web:** `web/src/code/DiffView.vue`, new modules `web/src/code/renderedModel.ts` and `web/src/code/RenderedDiff.ts`, new `web/src/text/tokens.ts` (the element mapping, moved out of `Markdown.ts`), `web/src/comment/anchor.ts`, new `web/src/comment/rendered.ts`, `web/src/comment/CommentSurface.vue`, `web/src/code/code.css`, `web/src/theme.css`.
- **Plugin and docs:** `plugin/skills/agent-office/SKILL.md`, `DESIGN.md`, `docs/guide.md`, `docs/roadmap.md`, `docs/architecture/security.md`.
- **No change** to the service, page data, stored answers, the sanitiser or the CSP. Pages already published get the button.
