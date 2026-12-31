## Context

`DiffView.vue` draws a parsed patch (`patch.ts`) file by file. Its rows' text nodes join to exactly the patch text, in both layouts, and comment anchors are offsets into that text (`anchor.ts`; `add-code-blocks` D15). Folded and collapsed lines stay in the DOM, hidden. `Markdown.ts` turns `marked` tokens into elements with `h()`, never HTML, with links through `safeHref`.

A patch holds only its hunks. Lines between them are not in the page at all.

## Goals and Non-Goals

**Goal:** read a Markdown change as a formatted document, see what changed in it, and comment on it there.

**Not in this change:** rendering any other file type (HTML and SVG would be agent markup in the page, which the app rules out); Rendered as the starting view; fetching the rest of the file; line-by-line comment controls (`add-line-comments`); syntax colour inside a changed code fence.

## Decisions

- **D1: the document with its changes marked (owner, 12/31/2026).** Over showing only the new version, which hides what was removed.
- **D2: comments work in Rendered in this change (owner, 12/31/2026).** Against the recommendation to leave them for `add-line-comments`.
- **D3: Markdown files only, each file its own toggle, starting as the diff (shown on the decisions page, 12/31/2026).** A file is Markdown when `languagePath` ends in `.md` or `.markdown`, in any case. A file with no hunks has no button.
- **D4: the rows stay, hidden.** Rendered hides the file's rows (`div.diff-raw`, with Show All) and draws beside them in `div.diff-rendered[data-ao-rendered]`, which the anchor walker skips as it skips `data-ao-ui`. So every stored offset, quote and `code` keeps its meaning, and nothing about anchors is stored differently. Passed over: anchoring to the rendered text, which would need a new anchor kind in the service and leave a comment in one view missing from the other.
- **D5: every drawn leaf knows its place in the patch.** Text in Rendered sits in spans that carry `data-ao-at`, the offset of their first character in the patch text, and hold a verbatim run of one patch line. A code view inside Rendered carries `data-ao-lines`, one offset per line, and its `.code-row`s are its leaves. Text that isn't verbatim in the source (an entity such as `&amp;`) is a leaf with no offset.
- **D6: a selection is moved onto the rows before anything reads it.** `sourceRange(range)` turns an end inside Rendered into the matching point in the hidden rows; `selectionAnchor` then works as it does today. If the selection holds any text of the new version, its ends are the first and last selected leaves of the new version, else those of the old one, so "30 14 days" quotes "14 days" and "30" alone quotes the removed line. Unchanged text counts as new. With no leaf that has an offset, nothing is offered. The rows of a file shown Rendered count as drawn.
- **D7: a comment is painted where the reader is.** `shownRange(range, nodes)` turns a range over hidden rows into one over the leaves whose text it covers, with the text nodes to measure. A comment none of whose words are drawn in Rendered (a `|---|` line, a link's address, a hunk header) keeps its range on the hidden rows, so it has no highlight there, stays in the Comments index, and opening it switches the file back to the diff: `div.diff-raw` is a fold (`data-ao-fold`), and `ao-unfold` on it turns Rendered off. A repaint opens no fold for a comment already placed (`add-comments-everywhere` D20), so pressing Rendered isn't undone.
- **D8: blocks are matched by content, then words.** Per hunk, the old text (context and removed lines) and the new (context and added lines) are each lexed with `marked`. Blocks are aligned by equal source; in each gap between equal blocks, blocks of the same type that share at least half their words are paired in order, and the rest are removed or added. Paired paragraphs and headings merge word by word; lists pair their items, quotes their blocks and tables their rows in the same way; a table whose columns differ, and a heading whose depth differs, count as not paired. A paired code fence merges line by line. The same `align` function does all of it.
- **D9: a word is its text and its formatting.** Making a word bold, or changing a link's address, marks the word as changed, because both are changes the reader would otherwise miss. A file whose changes show nowhere (rewrapped lines) says "No visible changes when rendered".
- **D10: limits.** Aligning compares at most 4,000,000 pairs for equal source and 10,000 pairs for likeness per gap; past either, the gap's old blocks draw as removed and its new ones as added. Rendered doesn't fold after 20 lines: it was asked for, and the file's own toggle closes it. It is worked out only while Rendered is on.
- **D11: front matter draws as code.** When a hunk starts at line 1 with `---`, the lines to the next `---` are one `yaml` block. As Markdown they would be a rule and one large heading, and every skill and OpenSpec file has them.
- **D12: new and deleted files draw clean,** under a note "New file" or "Deleted file". Marking every block says nothing.
- **D13: not by colour alone.** Changed text is in `ins` and `del`: words underlined or struck through; whole blocks with a 3 px edge and a `+` or `−` in the margin. Tints are two new tokens, `change-added` and `change-removed`, stronger than the diff tints, which are nearly white in light only because syntax colours must stay readable on them.
- **D14: Split is two columns in one grid,** each pair of blocks on a grid row so they stay level, the old column first in the DOM so a drag selects one side. Unchanged blocks show on both sides; the old side's copy is `inert`, so it isn't read twice, tabbed to or selected.
- **D15: `Markdown.ts` stays the only mapping from tokens to elements.** Its `blocks` and `inline` take a context that says how a text leaf and a code block are drawn. Links, images, raw HTML and unknown tokens behave as they do now. A `diff` fence inside a rendered file draws as a code view, so diff views never nest.

## Rule Mistakes Out

1. **Likely mistakes:** moving stored anchors is impossible, since the rows don't change (D4). Agent markup can't reach the page, since elements only come from `Markdown.ts` (D15; `no-html-sinks.test.ts` covers new files). Wrong offsets are caught by a test that every leaf's text equals the patch text at its offset, over a corpus.
2. **Is the copied code worth copying?** Yes: the fold event and `data-ao-ui` patterns in `DiffView.vue` are used as they are.
3. **Judgment to use safely:** only `shownRange` and `sourceRange` know both views. Everything else asks them.

## Interfaces

- `web/src/text/Markdown.ts`: `interface Draw { interactive: boolean; text(text: string): Child[]; code(token: Tokens.Code): Child[] }`, `drawBlocks(tokens, draw)`, `drawInline(tokens, draw)`; `Markdown` and `markdownText` keep their behaviour.
- `web/src/code/renderedModel.ts` (pure): `isMarkdownFile(file: PatchFile): boolean`; `align(old, now, same, alike)`; `renderHunk(hunk: Hunk, base: number): RenderedBlock[]`, where `base` is the hunk's offset in the patch.
- `web/src/code/RenderedDiff.ts`: the component, props `{ file: PatchFile; base: number; split: boolean; interactive: boolean }`, `base` being the file's offset in the patch.
- `web/src/comment/rendered.ts`: `sourceRange(range: AbstractRange): AbstractRange | null`; `shownRange(range: Range, nodes: readonly Text[]): { range: Range; nodes: readonly Text[] }`, the same objects when nothing it covers is shown Rendered.

## Global Constraints

- Styles use only `--ao-*` properties. No HTML sinks, no `style` attributes in markup, no CSP change.
- Works in the article and in a report's shadow root, and in WebKit as well as Chromium.
- Previews stay still: the button is disabled there, as Split is.

## Review Focus

Offsets (D5, D6) and highlights (D7) in lists, tables, quotes and code; reports as well as diff blocks; what a comment does when its file is toggled.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
