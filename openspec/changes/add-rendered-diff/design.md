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
- **D5: every drawn leaf knows its place in the patch.** Text in Rendered sits in spans that carry `data-ao-at`, the offset of their first character in the patch text, and hold a verbatim run of one patch line. An unchanged word in a changed block also carries `data-ao-old`, its offset on the removed line; a leaf of removed text carries `data-ao-old` alone. A code view carries `data-ao-lines` (and `data-ao-side="old"` for removed code), one offset per line, and its `.code-row`s are its leaves. `marked` gives no positions, so they are worked out by nesting, never by searching the file for a text: a character map of each side (its lines, without the patch's marks) is cut down token by token. A block inside a list item or quote is matched line by line as the end of its source line; inline tokens by a cursor through their parent's `raw`; a table row by splitting it at its unescaped pipes, with `\|` read as `|`. Text that doesn't fit gets no offset. Tests assert the exact offsets for repeated text (`[docs](docs) docs`, `1. 1 apple`, `| a | a |`), since equal text at a wrong offset proves nothing.
- **D6: a selection is moved onto the rows before anything reads it.** `sourceRange(range)` turns an end inside Rendered into the matching point in the hidden rows; `selectionAnchor` then works as it does today. If the selection holds any leaf with `data-ao-at`, its ends are the first and last of those, else of those with `data-ao-old`, so "30 14 days" quotes "14 days" and "30" alone quotes the removed line. With no leaf that has an offset, nothing is offered. A hidden row counts as drawn while its file's `.diff-rendered` is visible, so a collapsed file still offers nothing.
- **D7: a comment is painted where the reader is.** `shownRanges(range, nodes)` turns a range over hidden rows into ranges over the leaves whose text it covers, one per unbroken run, so a comment on `Lasts 14 days` doesn't paint the struck-through `30` between them. A leaf is covered when either of its offsets falls in the range; the versions' lines never overlap in the patch, so a comment on the new line can't reach the `30`. Both highlights take all the ranges, and boxes are measured over all of them. A comment none of whose words are drawn (a `|---|` line, a link's address, a hunk header) has no highlight in Rendered and stays in the Comments index.
  - **Opening one returns the file to the diff,** and only opening does: `showThread` alone sends `ao-unfold` to `div.diff-raw`, which is not a `data-ao-fold`. A new version, a refill or a recolour opens folds as they do today but never turns Rendered off. A report rewritten by a new version is drawn from nothing, so its diffs start as diffs, as Split does; keeping it would need state stored for each file.
  - **Going back to the diff keeps its comments in sight:** a comment that was highlighted in Rendered counts as newly placed when its rows return, so the fold it is in opens.
  - **This differs from the decisions page,** which said that opening a comment made in the diff switches its file back. That line fitted leaving comments for later. With comments in Rendered both kinds are stored alike, and switching back would throw the reader out of the view they chose. The owner is told before the pull request is opened.
- **D8: blocks are matched by content, then words.** Per hunk, the old text (context and removed lines) and the new (context and added lines) are each lexed with `marked`. Blocks are aligned by equal source; in each gap between equal blocks they are paired in order. A paragraph, heading, list item or table row pairs with one of its type that keeps at least half the old one's words; lists, quotes, tables and code fences pair by type, the likest first, so adding items doesn't redraw a list. The rest are removed or added. Paired paragraphs, headings and cells merge word by word, a run of unchanged spaces or punctuation between two changes counting as changed; lists pair their items, quotes and items their blocks, tables their rows, in the same way. A list that turns from bulleted to numbered, a table whose columns differ and a heading whose depth differs don't pair. `RenderedDiff` draws a paired fence itself, line by line and uncoloured, since a code view can't mark lines. The same `align` function does all of it.
- **D9: a word is its text and its formatting.** Making a word bold, or changing a link's address, marks the word as changed, because both are changes the reader would otherwise miss. A file whose changes show nowhere (rewrapped lines) says "No visible changes when rendered".
- **D10: limits.** Aligning compares at most 4,000,000 pairs for equal source and 10,000 pairs for likeness per gap; past either, the gap's old blocks draw as removed and its new ones as added. Rendered doesn't fold after 20 lines: it was asked for, and the file's own toggle closes it. It is worked out only while Rendered is on.
- **D11: front matter draws as code.** When a hunk starts at line 1 with `---`, the lines to the next `---` are one `yaml` block. As Markdown they would be a rule and one large heading, and every skill and OpenSpec file has them.
- **D12: new and deleted files draw clean,** under a note "New file" or "Deleted file". Marking every block says nothing. It narrows the page's "new blocks have a green edge", so the owner is told with D7.
- **D13: not by colour alone.** Changed text is in `ins` and `del`: words underlined or struck through; whole blocks with a 3 px edge and a `+` or `−` in the margin. The author's own `~~strikethrough~~` draws as `s` in Rendered, with a dotted line, so it isn't taken for a removal. Tints are two new tokens, `change-added` and `change-removed`, stronger than the diff tints, which are nearly white in light only because syntax colours must stay readable on them.
- **D14: Split is two columns in one grid,** each pair of blocks on a grid row so they stay level, the old column first in the DOM so a drag selects one side; the row is set through `el.style`, never a `style` attribute. Unchanged blocks show on both sides; the old side's copy is `inert`, so it isn't read twice, tabbed to or selected.
- **D15: one mapping from tokens to elements,** in `web/src/text/tokens.ts`, moved there from `Markdown.ts` so that `RenderedDiff` and `Markdown` can both use it without importing each other. It takes a context that says how a text leaf and a code block are drawn. Links, images, raw HTML and unknown tokens behave as they do now. A `diff` fence inside a rendered file draws as a code view, so diff views never nest.

## Rule Mistakes Out

1. **Likely mistakes:** moving stored anchors is impossible, since the rows don't change (D4). Agent markup can't reach the page, since elements only come from `tokens.ts` (D15; `no-html-sinks.test.ts` covers new files). Wrong offsets are caught by tests of the exact offset of repeated text (D5), beside one that every leaf's text equals the patch text there.
2. **Is the copied code worth copying?** Yes: the fold event and `data-ao-ui` patterns in `DiffView.vue` are used as they are.
3. **Judgment to use safely:** only `shownRanges` and `sourceRange` know both views. Everything else asks them.

## Interfaces

- `web/src/text/tokens.ts`: `interface Draw { strike: 'del' | 's'; text(text: string, token: Token): Child[]; code(token: Tokens.Code): Child[] }`, `drawBlocks(tokens, draw)`, and `leaves(tokens)` with `nest(leaves, same, draw)`, which split inline tokens into leaves with their formatting and build the elements again, for plain and merged text alike; `Markdown` and `markdownText` keep their behaviour.
  - `interface Wrap { key: string; draw(kids: Child[]): VNode }`, `interface Leaf { text: string; token: Token; path: readonly Wrap[]; br?: true }`, `leaves(tokens: Token[] | undefined, strike: 'del' | 's'): Leaf[]`, `nest<T extends Leaf>(items: readonly T[], same: (a: Wrap, b: Wrap) => boolean, draw: (run: readonly T[]) => Child[]): Child[]`: neighbours whose wraps are the `same` share an element.
- `web/src/code/renderedModel.ts` (pure): `isMarkdownFile(file: PatchFile): boolean`; `align(old, now, same, alike)`; `renderHunk(hunk: Hunk, base: number): RenderedHunk`, its parts with the offsets of any token's text, where `base` is the hunk's offset in the patch.
- `web/src/code/RenderedDiff.ts`: the component, props `{ file: PatchFile; base: number; split: boolean; interactive: boolean }`, `base` being the file's offset in the patch.
- `web/src/comment/rendered.ts`: `sourceRange(range: AbstractRange): AbstractRange | null`; `shownRanges(range: Range, nodes: readonly Text[]): { ranges: readonly Range[]; nodes: readonly Text[]; rendered: boolean }`, with the range itself when nothing it covers is shown Rendered. `Painted` keeps `range` (on the rows) for order, and gains `ranges` for what is painted, compared for a repaint, measured and scrolled to. Folds open for both, since a code view inside Rendered folds too.

## Global Constraints

- Styles use only `--ao-*` properties. No HTML sinks, no `style` attributes in markup, no CSP change.
- Works in the article and in a report's shadow root, and in WebKit as well as Chromium.
- Previews stay still: the button is disabled there, as Split is.

## Review Focus

Offsets (D5, D6) and highlights (D7) in lists, tables, quotes and code; reports as well as diff blocks; what a comment does when its file is toggled.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| Plan 1, 12/31/2026 | Independent subagent | A single range would paint the removed word inside a comment on the new line; unchanged words in a changed block had no old offset; a new version or a recolour could turn Rendered off; comments past line 20 lost their highlight on the way back; how offsets are found wasn't said, and its test couldn't fail; the author's strikethrough looked removed; two places that set the selection were missed; D7 differs from the decisions page without saying so | D5 to D8, D12, D13, the interfaces, tasks 1.2 to 2.3 and the tiers |
| Plan 2, 12/31/2026 | The same reviewer | `range` alone would leave highlights, scrolling and folds on the hidden rows; "new leaves, else old" dropped a comment's removed words; Rendered can't outlive a rewritten report | D7, `Painted`, `nest`'s signature, task 2.2 and the spec |
