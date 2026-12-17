# Design: Add Code Blocks

## Context

See the proposal for why. What the code does today, read on `main` at `29db631`:

- **Report code.** `render_report` (`crates/agent-office/src/service/browser_api.rs`) renders a Markdown report with pulldown-cmark and `REPORT_MARKDOWN_OPTIONS` (`crates/ao-core/src/shapes.rs`). A fence becomes `<pre><code class="language-<first word>">`. The UI sanitises with DOMPurify (`web/src/report/sanitize.ts`), which strips `class`. Chart fences are noted in a `beforeSanitizeAttributes` hook, before the class goes, and swapped for empty `data-ao-chart` hosts after sanitising. Every other fence ends as plain `pre > code` text.
- **The shadow root.** `ReportBody.vue` adopts a constructed sheet built from `report.css` and emits `filled` after each fill. `ReportView.vue` paints comment highlights on `filled`, as `Range`s over the root's text nodes.
- **Anchors.** `web/src/report/anchor.ts` counts UTF-16 offsets over the root's text nodes in document order, rejecting chart hosts. Splitting a text node into several keeps offsets; adding text, or reordering it, moves them. `locate` uses the offsets when the text there equals the quote, else the nearest occurrence of the quote.
- **Markdown fields.** `web/src/text/Markdown.ts` lexes with `marked` and builds elements with `h()`. A fence becomes `h('pre', [h('code', text)])`; its language is ignored. It is used by 13 components. Styles are `.md pre` and `.md code` in `web/src/app.css`, on `--ao-stripe`.
- **Blocks.** Content blocks are `text`, `callout`, `table` and `group` (`content_block!`, `Block`, `parse_block` and `BlockWalk` in `shapes.rs`). The UI repeats the list of content types in four places: `web/src/blocks/items.ts`, `showIf.ts`, `values.ts` and `BlocksPage.vue`.
- **CSP.** `CSP` in `crates/agent-office/src/service/shell.rs`, copied in `crates/agent-office/tests/browser_api.rs` and `web/e2e/live.spec.ts`, stated in browser-access "Strict CSP" and described in `docs/architecture/security.md`.
- **Colour rules.** `web/src/design/tokens.test.ts` keeps `theme.css` equal to `DESIGN.md`, checks 52 contrast pairs, and fails on any raw colour in `app.css`, `report.css` or a component style.

Where the code differs from what the request assumed:

- **`main` has moved.** `add-menu-bar-app` merged to `main` as `7396bb9` (PR 8) after this branch was cut from `29db631`. The request expected it unpushed. See Ordering and Overlap.
- **Shiki's `github-light` and `github-dark` fail contrast.** Checked against Shiki 4.6.1's theme files on 12/17/2026: `github-light`'s orange (`#e36209`, used for variables and parameters) is 3.49:1 on its own white ground, and `github-dark`'s comment grey (`#6a737d`) is 3.05:1 on its own ground and under 4.5:1 on any ground, black included. axe would fail both. GitHub's current themes, Shiki's `github-light-default` and `github-dark-default`, pass: their weakest foregrounds are 4.55:1 (`#6e7781` on white) and 6.15:1 (`#8b949e` on `#0d1117`). D13.
- **`element.style.setProperty` writes a `style` attribute.** The CSP allows it (CSSOM), but the DOM then holds a `style` attribute, which browser-ui "Block Pages Drawn From Their Blocks" forbids (`block_page_draws_every_block_type` checks that no element in the page body has one). Colours go through classes in a constructed stylesheet instead, which is also CSSOM, needs no attribute, and is how `report.css` already reaches the shadow root. D4.
- **The service serves no `.wasm` type.** `content_type` in `shell.rs` knows `js`, `css`, `svg`, `png` and `woff2`. Shiki's `shiki/wasm` entry ships the engine inside a JavaScript module (base64, gunzipped in the browser, then `WebAssembly.instantiate`), so no new asset type is needed. D20.
- **A Web Worker would need a second CSP change.** `new Worker(url)` is a Trusted Types script-URL sink, and the CSP allows only the `dompurify` and `vue` policies. D21.
- **The roadmap's item 2** says the highlighter "must mark tokens with classes". D4 keeps that.
- **`widen-page-column` lands first** (owner order, 12/17/2026; branch `feat/widen-page-column`, unmerged when this was written). It widens `.main` to 80 rem at 1,440 px windows and 100 rem at 1,920 px, caps text at the new `text-max` token (64 rem) with `.md > :not(pre, table)` in `app.css` and a list of text elements in `report.css`, stops charts at `content-max`, and says code and tables use the whole column (its D2). Its `web/e2e/layout.spec.ts` finds plan code as `.plan-section .md > pre` and report code as the report's `pre`. This change's views replace those `pre` elements, so it updates the caps and the locators (D7, D13, task 2.4).
- **Shiki's engine, read from `@shikijs/engine-oniguruma` 4.6.1 on 12/17/2026:** `shiki/wasm` re-exports its `wasm-inlined` module. Its MIT licence file names only Shiki's authors, though the WebAssembly is built from Oniguruma (BSD-2-Clause) and vscode-oniguruma (MIT); `pnpm licenses list` can't see either. D25.

## Goals / Non-Goals

**Goals**
- Code coloured as VS Code colours it, in both modes, wherever the UI draws code.
- Diffs drawn file by file, readable unified or side by side.
- One line per row everywhere, ready for comments on a line (owner request 3).
- No existing comment anchor moves.
- The CSP loosens by exactly `'wasm-unsafe-eval'`; nothing else in the browser's safety rules changes.
- The highlighter can be swapped by rewriting one module.

**Non-Goals**
- Comments on code lines in blocks, or a line-number scheme for diff comments (request 3).
- Expanding the unchanged lines between hunks: they aren't in the patch.
- Before-and-after file input, or computing diffs in the browser or the service.
- Word-level change marks inside a changed line.
- Colouring code in HTML reports.
- Line wrapping in code views; long lines scroll.
- A theme picker.

## Decisions

### D1. Shiki on Its WebAssembly Engine (Owner, 12/17/2026)

Highlighting uses Shiki with its Oniguruma engine compiled to WebAssembly, which runs VS Code's TextMate grammars as VS Code does.

Why: the owner wants best in class, and this is a local developer tool, so bundle size doesn't matter.

Passed over:
- **Shiki's JavaScript engine:** no CSP change, but it translates Oniguruma patterns to JavaScript regular expressions and a few grammars differ from VS Code. Kept reachable by D2.
- **Prism, highlight.js, lowlight, refractor:** regex grammars that differ from VS Code's, often by a lot.
- **A spike first:** the owner asked for a seam instead (D2).

### D2. One Seam, One Adapter (Owner, 12/17/2026)

All highlighting goes through one small interface our code owns, in `web/src/code/highlight.ts`: code and a language in, lines of tokens with a light and a dark colour out (Interfaces, Group 1). Only the adapter, `web/src/code/shiki.ts`, imports Shiki; a test fails if any other file does (`only_the_adapter_imports_shiki`). The limits of D10 are applied by the seam, so they hold whatever the adapter. Swapping to another highlighter, or to Shiki's JavaScript engine, rewrites the adapter, its import line in `highlight.ts` and its theme tests (the adapter's own tests in `highlight.test.ts`), nothing in the views.

The language table (ids, aliases, extensions and each grammar's loader) lives in the adapter too, so adding a language is one line there.

Why: the owner asked for a seam instead of a spike, so the engine choice stays cheap to undo.

### D3. `'wasm-unsafe-eval'` in `script-src` (Owner, 12/17/2026)

The CSP becomes: `default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue`.

- It permits compiling WebAssembly only. JavaScript `eval` and `new Function` stay refused; `wasm_compiles_and_eval_stays_blocked_under_the_csp` proves both.
- Inline styles stay blocked: `style-src` is unchanged and no colour is written as markup or a `style` attribute (D4).
- Trusted Types stay, with the same two policies. No HTML sink is added; `web/src/no-html-sinks.test.ts` gains `codeToHtml` and `codeToHast` as sinks, so the adapter can only ask for tokens.

Why: Oniguruma runs as WebAssembly, and browsers refuse to compile WebAssembly under a `script-src` without this keyword.

Passed over: `'unsafe-eval'`, which would also allow JavaScript eval.

### D4. Colours Through Classes in One Constructed Stylesheet (Planning, 12/17/2026; Accepted Assumption, 12/17/2026)

The owner's rule is that colours are set from our code through the CSSOM and never written as markup or a `style` attribute. The example given, `element.style.setProperty`, leaves a `style` attribute in the DOM (Context), so this plan sets them through a stylesheet instead:

- `web/src/code/colours.ts` keeps one `CSSStyleSheet`, built with `new CSSStyleSheet()` and filled with `insertRule`. Each distinct light colour, dark colour and font style gets one class, `ao-tk-<n>`, with the rule `.ao-tk-<n> { --code-light: <light>; --code-dark: <dark>; font-style: …; font-weight: … }`.
- `web/src/code/code.css` picks the mode: `.code-token { color: var(--code-light) }`, and under `prefers-color-scheme: dark`, `color: var(--code-dark)`. It holds no raw colour, so `css_uses_only_theme_properties` scans it too.
- The sheet is adopted by the document once, and by each report's shadow root beside `report.css` and `code.css`.
- A token with no colour gets no class and draws in `ink`.

Why: it meets the rule in letter and spirit, keeps `block_page_draws_every_block_type` true, and matches the roadmap's "mark tokens with classes".

Passed over: `style.setProperty` per token (leaves `style` attributes; tens of thousands of them on a large page).

### D5. Colour Wherever Code Is Drawn (Owner, 12/17/2026)

- Fenced code in Markdown reports (D19).
- Every fence drawn by `web/src/text/Markdown.ts`, which covers summaries, replies, text and callout blocks, plans, drafts and every other Markdown field.
- The `code` and `diff` blocks.

Why: there is one Markdown drawer, and code coloured in one place but grey in another would look broken.

### D6. Diffs Are Patch Text, Parsed in the Browser Only (Owner, 12/17/2026)

A `diff` block's `patch`, and a `diff` or `patch` fence, hold text exactly as `git diff` prints it.
- The service checks only size and line count (D9). It never parses a patch, so the service and the browser can't disagree about one.
- The browser parses it (`web/src/code/patch.ts`, D18). If it can't, it draws the text as code (D18).
- Gaps between hunks show as fixed markers, "18 unchanged lines" ("1 unchanged line"), because those lines aren't in the patch. A hunk that starts after line 1 gets one above it too. Nothing follows the last hunk: the file's length isn't known.

Why: agents already have the patch, nothing needs translating, and it is small.

Passed over: before-and-after files, which would let hidden lines expand but are much larger and make agents gather both versions.

### D7. Unified, With a Split Toggle per File (Owner, 12/17/2026)

Each file shows unified at first, with a Split button (`aria-pressed`) that draws it side by side: old on the left, new on the right, context on both sides, and within each run of changes the removed and added lines paired in order (the first removed beside the first added, and so on; the longer side's extra lines face an empty cell). Split is not remembered across reloads.

How it keeps anchors still (D15): the DOM is the same in both layouts, and only a class on the file changes. A run of changes is one element holding an old column (its removed lines) and a new column (its added lines), in patch order. Unified stacks the columns; Split puts them side by side with CSS grid. A context row holds its line once, as page text, plus a second copy for Split's other side, marked `data-ao-ui` and hidden in unified. In Split, lines don't wrap and every row keeps one line height, so pairs stay level.

Width: a diff view, in either layout, takes the whole width of its box, however wide `widen-page-column` makes the column; Split gives each side half. Code is not text for the `text-max` cap (`widen-page-column` D2). Code inside a box that is capped whole (a callout, a question or option card, a note, a decision's ask, the summary) stays at that box's width; that is accepted, since the box is text first. `split_uses_the_whole_column` checks it at a 1,920 px window, on a plan section's fence (a summary stays at `text-max`, and code in it with it).

### D8. Long Content Folds, and Folded Lines Stay in the DOM (Owner, 12/17/2026)

- A code view of more than 20 lines shows lines 1–20, then a toggle, "Show all N lines", which becomes "Show first 20 lines" (`aria-expanded`).
- A diff file folds after its 20th line of code (context, removed and added lines; hunk headers and markers don't count), with "Show all N lines" counting the same lines. Where line 20 falls:
  - outside a run of changes, or in a run with one side only (a new or deleted file is one such run): the fold falls right after it;
  - in a run with both removed and added lines: the run folds at the same pair on both sides. With r of the run's lines before the fold point, each side shows its first min(its length, ⌈r/2⌉) lines (at least one), and the rest of both sides folds, so Split's pairs stay level. So with 10 lines left, a run of 2 removed and 30 added shows both removed and 5 added.
- In unified view such a fold leaves removed lines hidden between two shown groups. While folded, a marker "N more removed lines" ("1 more removed line"), marked `data-ao-ui` and so out of anchors, stands where the removed side folds, in both layouts.
- A file's folded lines may sit in several wrappers (the rest of a run's old column, the rest of its new column, then everything after); Show All, `beforematch` on any of them, and a comment on any of them (D15) open them all.
- In a diff of more than five files, files six onward start collapsed to their headers. Every file has a collapse toggle (`aria-expanded`).
- Folded lines are one wrapper element with `hidden="until-found"`, so find in page can reveal them; its `beforematch` event unfolds the view. Where the browser lacks `until-found` (checked with `'onbeforematch' in document.body`), the wrapper is plainly `hidden`. Collapsed files use plain `hidden`.

Why: comment anchors count text in the DOM; lines removed from the DOM would move every offset after them. The diff fold counts lines of code, not runs, so a 300-line new file folds like a 300-line code block (review round 1).

### D9. Block Shapes and Limits (Accepted Assumption, 12/17/2026)

- `code`: `language` (1–40 code points, more than white space, any value), `source`, `title?`.
- `diff`: `patch`, `title?`.
- Both are content blocks with the usual optional `id` and `showIf`; neither is an input.
- `source` and `patch` hold more than white space, and are each at most 262,144 bytes as UTF-8 and 5,000 lines. Lines count one per `\n` plus one, not counting a `\n` that ends the text. `title` is 1–200 code points, more than white space. Failures are `InvalidData` at the field's path, such as `blocks[3].source`, as other block limits are.
- They count toward the page's 300 blocks, and the page's 512 KiB, depth and node limits still apply.
- Settled at group 2 (12/17/2026): the views count lines the same way. `splitLines` gives no empty last row for text that ends in `\n` (the last row keeps its `\n`), and empty text is one empty row. Shiki splits on every `\n`, so for such text its last line is empty; the seam's `highlightCode` drops it, so the highlighter's lines and `splitLines`'s rows always match, one for one. The 2,000-line colouring cap (D10) counts this way too, so a final `\n` never tips code over it.

Why: room for a large file or patch. The page's 512 KiB, counted on the stored JSON, is the real bound: one block at the cap fits with room to spare, but two at the cap don't once line breaks and quotes are escaped.

### D10. Sixteen Languages, Uncoloured When in Doubt (Accepted Assumption, 12/17/2026; Line Cap by Planning)

Languages (Shiki id, aliases, extensions):

| Language | Shiki Id | Aliases | Extensions |
|---|---|---|---|
| TypeScript | `typescript` | `ts`, `mts`, `cts` | `.ts`, `.mts`, `.cts` |
| TSX | `tsx` (loaded for `.tsx` only) | | `.tsx` |
| JavaScript | `javascript` | `js`, `mjs`, `cjs`, `jsx` | `.js`, `.mjs`, `.cjs`, `.jsx` |
| Rust | `rust` | `rs` | `.rs` |
| Python | `python` | `py` | `.py` |
| Go | `go` | `golang` | `.go` |
| Java | `java` | | `.java` |
| C# | `csharp` | `cs`, `c#` | `.cs` |
| JSON | `json` | | `.json` |
| YAML | `yaml` | `yml` | `.yaml`, `.yml` |
| TOML | `toml` | | `.toml` |
| Bash | `shellscript` | `bash`, `sh`, `shell`, `zsh` | `.sh`, `.bash`, `.zsh` |
| SQL | `sql` | | `.sql` |
| CSS | `css` | | `.css` |
| HTML | `html` | `htm` | `.html`, `.htm` |
| Markdown | `markdown` | `md` | `.md` |
| Diff | `diff` | `patch` | `.diff`, `.patch` |

Names match without regard to case; a fence's language is its info string's first word. TSX is a grammar, not a seventeenth language: `.tsx` files in diffs would otherwise colour wrongly as TypeScript. A ` ```tsx ` fence resolves too, since a fence word matches grammar ids as well as aliases.

Drawn uncoloured, never as an error:
- an unknown language, or none;
- code over 65,536 bytes (UTF-8) or 2,000 lines (for a diff, its whole patch);
- a single line over 1,000 characters (JavaScript string length), through Shiki's `tokenizeMaxLineLength`, while the lines around it colour. The line cap is the planner's addition, against minified files (Risks). As built after the T3 branch review, `highlightCode` also makes any line over the cap one plain token itself, so the cap holds whatever the adapter does (`seam_keeps_long_lines_plain_whatever_the_adapter`).

### D11. A Diff's Language and Whole-Run Colouring (Accepted Assumption, 12/17/2026)

Each file's language comes from its path's extension (the new path, or the old one for a deleted file). Within each hunk, the old side (context and removed lines, without their marks) and the new side (context and added lines) are each highlighted as one text, and the tokens mapped back to their rows; a context row takes the new side's tokens. So a string or comment that spans lines colours correctly. The `+`, `-` and space marks are never coloured. Hunks are highlighted separately, because the lines between them are missing.

### D12. Not by Colour Alone (Accepted Assumption, 12/17/2026; Edge by Planning, Owner 12/17/2026)

- Every changed row begins with its mark, the patch line's own first character (`+`, `-` or a space), kept as page text (D15) and drawn in `ink`. Only line numbers are CSS.
- Added and removed rows sit on two new tokens, `diff-added` and `diff-removed`, defined in both modes. `ink`, `muted` and every theme foreground must meet 4.5:1 on them (`design_tokens_meet_contrast`, `code_theme_meets_contrast`).
- Because `github-light-default`'s comment grey is only 4.55:1 on white, the light tints must be very pale (relative luminance about 0.99). So each changed row also carries a 3 px left edge in `working` or `danger`, which already meet 3:1 on `surface`. The edge is an owner question (Open Questions 2).
- The fold, Split, Copy and collapse controls, file headers and markers use existing tokens.

### D13. GitHub's Default Themes, Recorded as an Exception (Accepted Assumption, 12/17/2026; Theme Ids by Planning, Accepted 12/17/2026; Ground Owner 12/17/2026)

Code colours come from GitHub's light and dark themes, switching with the app's mode, as one setting (`THEMES` in `shiki.ts`). This is a recorded exception to the house rule that every colour is a design token (`add-block-pages` D6; `DESIGN.md` Colors).

The ids are `github-light-default` and `github-dark-default`, not Shiki's `github-light` and `github-dark`, which fail 4.5:1 (Context). The `-default` pair is what GitHub and VS Code's GitHub Theme extension ship today as "GitHub Light Default" and "GitHub Dark Default".

Guards:
- `code_theme_meets_contrast` computes every foreground the themes can draw against `surface`, `diff-added` and `diff-removed` in its mode, so a Shiki upgrade that changes a colour fails a test.
- The views draw no theme background. A rule that sets a background of its own and whose foreground is unreadable without it (under 4.5:1 on its theme's own ground, in either theme) is drawn without colour in both themes: today `carriage-return`, `markup.ignored` and `markup.untracked` (`#f6f8fa` is 1.06:1 and `#eaeef2` 1.17:1 on white; `#161b22` is 1.09:1 on `#0d1117`). The other rules with a background keep their foregrounds, so a `diff`-language code view still marks `+` and `-` lines (D18): `markup.inserted`, `markup.deleted` and `markup.changed`, with `meta.diff.header.from-file`, `meta.diff.header.to-file` and their `punctuation.definition` scopes. `code_theme_meets_contrast` checks those kept foregrounds with the rest.
  - Found at group 1 (12/17/2026): the plan's example, `invalid.illegal`, has no background in these themes, and dropping every rule with one would have left a diff's `+` and `-` lines plain, against the owner's answer on D18. The coordinator settled it the same day: drop only the unreadable ones. The kept foregrounds on `surface` (`#FFFFFF` light, `#111A2B` dark): `#82071e` 10.51:1, `#116329` 7.39:1 and `#953800` 7.39:1 in light; `#ffa198` 8.95:1, `#7ee787` 11.33:1 and `#ffa657` 8.99:1 in dark.
- Code views sit on `surface` with a 1 px `line` edge, everywhere, including Markdown fences, which today sit on `stripe`: the light theme's comment grey is 3.7:1 on `stripe`. The move is an owner question (Open Questions 3).
- Code under a comment highlight draws in `ink`: `report.css`'s `::highlight(ao-comment)` gains `color: var(--ao-ink)`, as `mark` already has. Theme colours aren't checked on `highlight` and some fail there (`#6e7781` is 3.53:1 on light `highlight`, `#8b949e` 3.68:1 on dark). Chosen over adding `highlight` to `code_theme_meets_contrast`, which those two colours would fail, and over a second set of colours per token. `comment_highlight_draws_code_in_ink` checks the rule; `ink` on `highlight` is already a checked pair.
- Code views take the whole width of their box (D7); `app.css`'s `.md > :not(pre, table)` cap becomes `.md > :not(pre, table, .code-view, .diff-view)`, and the views use no `p`, list, `dl`, `blockquote`, `details` or heading element, so `report.css`'s text cap doesn't reach inside them.
- axe runs over coloured code and diffs in both modes.

Passed over: `github-light-high-contrast` and `github-dark-high-contrast` (pass easily, but look unlike GitHub).

### D14. Loading in the Background; Reports Wait to Paint Comments (Accepted Assumption, 12/17/2026; Timings and Lazy Grammars by Planning)

- `startHighlighter()` runs from `web/src/main.ts` after the app mounts, at idle (`requestIdleCallback` with a 1,000 ms timeout), so it never delays the first draw. As built after the T3 branch review: `startWhenIdle()` in `highlight.ts` does this, and where there is no `requestIdleCallback` (Safari) starts it on a 1 ms timer instead (`highlighter_starts_without_request_idle_callback`, unit and e2e). It loads the engine and both themes only. Each grammar loads the first time a view asks for its language (`Highlighter.prepare`), once, so a page with no code pays for no grammar.
- The seam's state is a Vue `shallowRef`: `loading`, then `ready` or `failed`. It also sets `data-ao-highlighter` on the root element to `loading`, `ready` or `failed`, which tests wait on.
- Every view draws plain at once, with `data-ao-colour="pending"` on its wrapper, and takes colours when the state is `ready` and its grammar is prepared. It then sets `data-ao-colour="done"` (also when it stays plain by rule or on failure) and calls its `onColoured` callback. Only colours change: the same text in the same monospace layout, so nothing moves on screen. Tests wait on `data-ao-colour`.
- A report holding code draws it plain, waits for `whenReadyFor(languages, paths, 3000)` (the engine and the grammars its views need ready, failed, or 3 seconds; a diff host's needs are its files' paths from `parsePatch`, or the `diff` language when it doesn't parse), lets the views recolour (`nextTick`), and only then emits `filled`, which paints comment highlights (`ReportView.vue`). A newer fill cancels an older one's wait (a fill counter). A report with no code emits `filled` at once, as today.
- Recolouring replaces a view's text nodes, which empties any highlight range over them. So if a view of the current fill colours after its `filled` (the 3-second wait ran out, or a grammar came late), `ReportBody` emits `recoloured` on the next tick, at most once per tick. `ReportView`'s `recoloured()` rebuilds the highlights and runs `unfoldTouched`, but unlike `filled()` it keeps `selected` and `tooLong`: a selection being commented on is an anchor of offsets, which the recolour doesn't move. The browser's own selection over replaced text nodes does move, so `recoloured()` rebuilds it from those offsets (`rangeOf`, then `setBaseAndExtent`). A view never recolours twice, so this happens at most once per view. `late_colour_repaints_comment_highlights` and `late_colour_keeps_a_selection_in_progress` check it.
- If loading fails, the state is `failed`, every view stays plain, and an error is logged to the console once.
- As built at group 3 (12/17/2026):
  - `whenSettled` and `whenReadyFor` wait for a start that hasn't happened yet. As group 1 wrote them, a wait begun before `startHighlighter` (a report fills at mount, before the idle start) took the whole timeout; now the seam's settle promise exists from the start and the wait races it with the timeout (`when_ready_for_waits_for_a_late_start`).
  - `ReportBody` waits for `whenReadyFor` and for each of the fill's views to call `onColoured` once (coloured, or plain by rule or failure), raced with the 3-second limit, then a `nextTick`. The limit's timer is cleared once the race settles (`withTimeout`, `waits_clear_their_timers`). Waiting on the views too removes a race between `whenReadyFor` resolving and the views' own recolour, which could otherwise paint comments over text nodes about to be replaced; a late view still sends `recoloured`.

### D15. Anchors Don't Move (Accepted Assumption, 12/17/2026; Mechanism by Planning)

- **The code's own text is unchanged.** A view's rows hold the code's characters, line breaks included, as text nodes in order: joined, they are exactly the fence's text as drawn before this change. A diff view also keeps each file's raw header lines (`diff --git`, `index`, `---`, `+++` and the extended headers) as page text, in a `hidden` element in place, since they were part of the fence's text.
  - Known limit, recorded after the T3 branch review (12/17/2026): an old comment whose quote is in those header lines still lands on the same text, but its highlight is in the hidden element, so it doesn't show; the comment is still listed. Hiding the lines visually instead (a screen-reader-only style) was weighed and not taken: the highlight would paint on text no one can see, and screen readers would read every header line beside the path they already hear. Showing the raw headers in the file header would change the design.
- **Diff marks are page text.** A diff row holds its patch line as written, its `+`, `-` or space first, so the marks count, as they did in the plain fence.
- **Everything the view adds is out of the count.** Line numbers are CSS (`::before { content: attr(data-n) }` with `user-select: none`), so they are neither text nodes nor copied with a selection. Titles, file headers, Copy, Show All, Split, collapse toggles, the unchanged-lines markers and Split's second copy of context lines are elements marked `data-ao-ui`; `anchor.ts` rejects them as it rejects chart hosts, a selection that starts or ends in one offers no Comment, and highlights don't paint there.
- **Layouts don't reorder text** (D7), and folding hides without removing (D8).
- **Highlights skip the view's parts.** A comment's ranges can run across a view, so `report.css` gets `[data-ao-ui]::highlight(ao-comment), [data-ao-ui] *::highlight(ao-comment) { background-color: transparent; color: currentcolor }`, as chart hosts have. With `currentcolor` the parts keep their own colours (Copy and Show All stay `primary`) instead of taking the comment rule's `ink`. `comment_highlight_skips_code_view_parts` checks the rule.
  - Found at group 3 (12/17/2026): the comment rule's new `color: var(--ao-ink)` also reached chart text under a range across a chart, which `comment_across_chart_leaves_chart_unhighlighted` caught. The chart rule gains `color: currentcolor`, so chart text keeps its own colour, as before. `report_preview_is_sanitised` now counts three adopted sheets (report, code, colours) where it counted one, since a report's shadow root adopts all three (Interfaces, Group 3).
- **A comment on folded code opens it.** After painting, `ReportView` finds each fold wrapper and collapsed file body (`[data-ao-fold]`) that a highlight range touches (`Range.intersectsNode`) and dispatches an `ao-unfold` event on it; the views open on `ao-unfold` as on `beforematch`. Opening changes no text, so the ranges stay valid. A range counts only when it covers some of the fold's text: one that meets a fold only at its edge, such as a comment on line 20 with its line break, ending at offset 0 of the fold's first text, leaves it closed (after the T3 branch review: `range_ending_at_a_fold_leaves_it_closed`, `comment_on_the_last_shown_line_leaves_the_fold_closed`). This runs on `filled` and `recoloured` only, not on the repaint when an answer or version arrives, so code the reader folded again stays folded (`code_collapsed_again_stays_collapsed`). Without it a highlight inside `hidden` content never shows. `comment_on_folded_code_unfolds_its_view` checks it.
- `comment_anchor_on_report_code_keeps_its_offsets` and `diff_in_report_keeps_comment_offsets` build anchors from the plain fence text, as an old comment holds them, and check they land exactly.

`data-ao-ui`, `data-ao-chart`, `data-ao-code`, `data-ao-fold` and `data-ao-colour` can't come from agent markup: the sanitiser allows no data attributes.

### D16. Every Line Is Its Own Row (Accepted Assumption, 12/17/2026)

Code rows and diff rows are one element per line, carrying its line number(s) as data attributes (`data-n` in code; `data-o` and `data-n` in diffs), so owner request 3 can anchor a comment to a file and line. Which number a diff comment uses is left to request 3.

### D17. Copy (Accepted Assumption, 12/17/2026; Feedback by Planning)

Each code view and each diff file has a Copy button. A code view copies its code; a diff file copies its part of the patch exactly as given, from its first header line to the line before the next file's, so `git apply` takes it. The preamble (D18) is never copied. The button uses `navigator.clipboard.writeText`, reads "Copied" for 2 seconds, and a polite status says "Copied". A failed write reads "Copy failed" for 2 seconds.

### D18. Patch Parsing Rules (Planning, 12/17/2026; Fallback Owner 12/17/2026)

`parsePatch(text)` reads lines split after each `\n`:
- **Files** start at `diff --git a/<old> b/<new>`, or, for `diff -u` output, at a `--- ` line followed by a `+++ ` line. Extended headers are read: `old mode`, `new mode`, `deleted file mode`, `new file mode`, `similarity index`, `dissimilarity index`, `rename from`, `rename to`, `copy from`, `copy to`, `index`, and `Binary files … differ`. `/dev/null` marks an added or deleted file. Paths in quotes are unquoted as git quotes them.
- **Hunks** are `@@ -a[,b] +c[,d] @@[ section]`; the counts default to 1. The lines that follow must match the counts exactly: `' '` context, `-` removed, `+` added, and `\ No newline at end of file` (which counts for neither side). A mismatch fails the parse.
- **A file with no hunks** (a mode change, a pure rename, a binary file) is a header only: "Binary file not shown", "Renamed without changes" or "Mode changed".
- **Text before the first file** (such as a commit message from `git show`) is the preamble, drawn as plain text above the files.
- **A `\r` before `\n`** stays in the line's text and is not drawn specially.
- **Anything else fails the parse**, and the whole patch draws as a code view in the `diff` language (coloured by its grammar, with Copy and Show All). The owner's rule was "plain text"; this is plain text with the diff grammar's colours, which still marks `+` and `-` lines. An owner question (Open Questions 1).
- As built at group 4, with the review's decisions (12/17/2026):
  - Blank or white space lines after a file's last hunk or header are kept as text, never dropped: between files they belong to the previous file (`PatchFile.blankAfter`, part of its `raw`, so Copy writes them), and after the last file they are `Patch.trailer`, drawn as a plain text node after the files, as the preamble is drawn before them. The anchor walker's text still equals the patch. Blank lines between hunks still fail.
  - An empty line inside a hunk, where a context line's space was stripped, counts as context. It has no mark (`lineMark` gives ''), so its row is just its line break, written once.
  - Still fallbacks, drawn as `diff` code: a `-- ` signature trailer from `git format-patch`, a `GIT binary patch` body, and multi-file `diff -ru` output (its `diff -ru …` and `Only in …` lines between files).
  - A mixed run whose sides both show whole at the fold point moves the fold to the next part, or there is no fold when nothing follows, so Show All always shows more (D8).
  - Header-only files say what changed: "Binary file not shown", "Renamed without changes", "Copied without changes", "Mode changed", "Empty file added" or "Empty file deleted".
  - Each file is a `group` named by its path (`aria-labelledby` on the path in its toggle, with ids from a per-page counter, since report hosts are separate Vue roots); its scrollable `pre` is "Diff of <path>".
  - After the T3 branch review: a code or diff box is a tab stop only while it scrolls sideways (`vScrollFocus` in `web/src/code/scrollFocus.ts` sets `tabindex="0"` while `scrollWidth > clientWidth`, rechecked when the view redraws and, through a `ResizeObserver` on the box and on its `<code>`, when either changes size). Watching the `<code>` came from the confirmation pass (M1): Split widens only the code, so the box kept its size and a new-file diff that fitted unified scrolled in Split with no tab stop, which axe flagged (`split_makes_a_wide_diff_a_tab_stop`). It keeps its `group` role and name either way. `wide_code_scrolls_from_keyboard` also checks that a box that fits is no tab stop until a narrower window makes it scroll; `code_controls_work_from_keyboard` now goes from Show All straight to Copy. `failed_highlighter_leaves_code_plain_and_paints_comments_soon` checks that with the highlighter's chunk refused, views end `done` and plain and comments paint well inside the 3 s cap; `comment_highlight_lands_after_code_is_coloured` checks its plain state at 300 ms, not after 1 s, so it no longer depends on the cap's length.
  - A hunk side ending in an empty line is highlighted with a final line break added, so `highlightCode`'s dropped last row is the added one and the rows still line up (`diff_hunk_ending_in_a_blank_line_is_coloured`).

### D19. Fences (Planning, 12/17/2026)

- **No line numbers on fences**, in Markdown fields or reports: the request asked for numbers on code blocks; fences are snippets inside prose.
- **`diff` and `patch` fences draw the diff view**, in Markdown fields and Markdown reports (owner, 12/17/2026, for `diff`; `patch` by planning).
- **A `code` block with language `diff`** draws as a code view with the diff grammar, not the diff view; the `diff` block is the way to ask for the view.
- **HTML reports stay uncoloured.** Their `class` is stripped, so the language isn't known, and charts already apply only to Markdown reports.
- **Report fences:** the sanitiser's `beforeSanitizeAttributes` hook notes a `pre` whose child `code` has exactly one class `language-<word>` (not `language-chart`), or no class, with its language only. After sanitising, each noted `pre`'s text is read with `textContent` from the sanitised tree, as chart specs are (`sanitize.ts`, `chartSpecs.set(host, pre.textContent ?? '')`), so the text is what the sanitiser kept; then the `pre` becomes an empty `div[data-ao-code]` host, and `codeFence(host)` returns `{ language?, text }`. `ReportBody.vue` renders a `CodeView` or `DiffView` into each host with Vue's `render()`, as it does charts.

### D20. The WebAssembly Ships Inside a JavaScript Chunk (Planning, 12/17/2026)

The adapter loads the engine with `createOnigurumaEngine(import('shiki/wasm'))`. That module holds the binary as base64 text, gunzips it with `DecompressionStream`, and calls `WebAssembly.instantiate`, with no fetch and no `eval`. Vite emits it as a hashed `.js` asset, which the service already serves.

Rechecked for review round 1, which read the binary as plain base64: in 4.6.1's `wasm-inlined.mjs` the base64 begins `H4sI`, the gzip header, and is piped through `DecompressionStream("gzip")`. Neither step needs a CSP keyword. `shiki`'s `./wasm` export also has an `unwasm` condition pointing at `dist/onig.wasm`, which Vite doesn't use by default; `build_ships_no_wasm_file` fails if a `.wasm` file ever lands in `web/dist`.

Passed over: a `.wasm` asset with `instantiateStreaming`, which needs `application/wasm` added to `shell.rs`'s `content_type`, and Vite's `assetsInlineLimit: 0` and asset handling checked for it.

### D21. Highlighting on the Main Thread (Planning, 12/17/2026)

Views highlight on the main thread, one view per task, yielding between views (`setTimeout(0)` batches), within D10's caps.

Passed over: a Web Worker. Under `require-trusted-types-for 'script'`, `new Worker(url)` needs a Trusted Types policy to make the script URL, which is a second CSP change (`trusted-types dompurify vue <policy>`) beyond the owner's decision.

As built (12/17/2026, after the T3 branch review): until then every view resumed from the same `prepare()` promise, so a page of large fences coloured in one long task (a reviewer measured 1.26 s for seven 63 KB TypeScript fences; 501 ms in headless Chromium). `queueHighlight(job)` in `highlight.ts` now runs jobs first in first out in `setTimeout(0)` tasks: a `CodeView`'s `highlightCode`, or one diff file's `colourHunk` calls, each a job. A task runs jobs until 8 ms have passed (`SLICE_MS`, at least one job), then yields, so a slow job ends its task while quick ones share one rather than each paying the 4 ms that nested timers wait after the fifth (confirmation pass, m1; `quick_jobs_share_a_task`). Timers rather than a MessageChannel, so other timers, such as the report's colour wait, still run between tasks. A diff queues all its files' jobs at once. Each view rechecks its run token after the await, so a newer run drops the stale result, and `onColoured` still fires once per view when it is done, so D14's waits are unchanged. Tests: `views_colour_one_per_task`, `diff_view_colours_one_file_per_task` and the e2e `large_code_colours_without_long_tasks` (no long task over 250 ms while seven such fences colour; about 110 ms measured).

### D22. One Content-Block List in the UI (Planning, 12/17/2026)

`isContentBlock(block)` in `web/src/blocks/items.ts` replaces the four repeated lists (`items.ts`, `showIf.ts`, `values.ts`, `BlocksPage.vue`) and `BlockList.vue`'s content branch reads it too. Adding `code` and `diff` is then one change, and the next content type can't be missed in one place.

### D23. One Change, Groups Reviewed One by One (Accepted Assumption, 12/17/2026)

The work is one change, built in the groups of `tasks.md`, each reviewed on its own before the next starts, then a T3 branch review.

### D24. Docs (12/17/2026)

Per AGENTS.md "Keeping Docs Current", each in the group whose work it describes:
- `docs/architecture/security.md`: the CSP bullet names `'wasm-unsafe-eval'` and what it allows (group 1); Agent Text and Reports says code fences are recognised while DOMPurify walks the tree and drawn by the UI after sanitising, and that colours are classes in a constructed sheet (group 3).
- `docs/architecture/README.md`: the Web UI paragraph names `web/src/code/` (the seam, the adapter, the views) (group 1). Known Gaps: none expected; any found while building is added in its group.
- `THIRD-PARTY-NOTICES.md`: regenerated with `scripts/release/notices.sh` when `shiki` arrives, with the embedded components of D25 (group 1). `docs/operations.md`, Third-party notices: the `scripts/release/embedded/` folder and when to update it (group 1).
- `DESIGN.md`: the Code component and the Colors exception (group 2); the Diffs component and the two tint tokens (group 4).
- `docs/guide.md`: code in pages (group 2), code in reports (group 3), diffs (group 4), the two blocks (group 5).
- `plugin/skills/agent-office/SKILL.md` and its block example (group 6).
- `docs/roadmap.md`: the row In progress at group 0; Done, with the Owner Requests item 2 note, at archive.
- No change to `docs/architecture/concepts.md` or the binding pages: no role, contract, rule or must-provide capability changes. The Owner UI still draws agent text as text and reports as sanitised markup.

### D25. Components Built Into a Package's Files Are Listed by Hand (Planning, 12/17/2026)

`notices.sh` lists what `cargo metadata` and `pnpm licenses list` report, with each package's own licence files. Shiki's WebAssembly is built from Oniguruma (BSD-2-Clause, which requires its notice in binary redistributions) and vscode-oniguruma (MIT), and neither is a package or named in `@shikijs/engine-oniguruma`'s licence file. The same holds for the 17 grammars `@shikijs/langs` ships and the two themes in `@shikijs/themes`: their JSON comes from other authors (VS Code's grammars and the repositories they derive from, TextMate's bundles, Primer's GitHub theme), whose licences the packages' own MIT files don't name.

- New folder `scripts/release/embedded/`, one file per component: a first line `name|version|licence|carrier@version` (the carrier is the package whose files hold it, such as `@shikijs/engine-oniguruma@4.6.1`, at the version the entry was checked against), then the licence text as the component's own repository publishes it.
- `notices.sh` adds an Embedded Components table (component, version, licence, carried by) and files each text with the others, once per distinct text. It exits 1 if a carrier is not in pnpm's production list at the entry's version, so a stale entry is caught when the carrier goes or updates.
- Grammars and themes: one entry per upstream source of the shipped grammars and themes, from Shiki's source lists at the pinned versions (`tm-grammars` 1.32.22 and `tm-themes` 1.12.12, the versions Shiki 4.6.1's lockfile resolves), and for each VS Code grammar, the upstream its extension's `cgmanifest.json` names at that commit. The text is the upstream's licence file at the recorded commit, or, where VS Code's `cgmanifest.json` records a `licenseDetail` (the text VS Code ships for it, which also names what the upstream itself derives from), that text; TextMate bundles with no licence file take the licence section of their `README.mdown`.
- Versions are read from the carrier's source or build notes at group 1, not guessed. Group 1 also checks whether the Emscripten build carries Emscripten's runtime or musl libc code under their own licences, and adds an entry for each that it does.
- Tests: `notices_list_embedded_components` in `scripts/release/test.sh` (fixtures: the table names the component, its text appears once, a missing carrier fails) and `notices_name_oniguruma_and_vscode_oniguruma` in `web/src/code/seam.test.ts` (the committed `THIRD-PARTY-NOTICES.md` names both and holds the BSD-2-Clause conditions).

Why: the release carries their code, so the notices must carry their licences; a hand list with a carrier check is the smallest thing that stays true.

Found at group 1 (12/17/2026), from Shiki's source at `v4.6.1` and the binary: `@shikijs/engine-oniguruma` 4.6.1 inlines `vscode-oniguruma/release/onig.wasm` from vscode-oniguruma 1.7.0 (Shiki's workspace catalog pins it), byte for byte the same as `shiki/dist/onig.wasm`. vscode-oniguruma 1.7.0's `deps/oniguruma` submodule is Oniguruma's `v6.9.8` tag (its `NOTICES.txt` still says 6.9.5_rev1, out of date), and its build container installs Emscripten 3.1.21. The binary's imports and exports (`emscripten_resize_heap`, `fd_write`, `__errno_location`, `stackSave`) and musl's `printf` strings (`-+   0X0x`, `(null)`) show Emscripten's system library and its musl libc (1.2.2 in Emscripten 3.1.21) are compiled in, and the engine's JavaScript glue is adapted from Emscripten's. So the folder holds four entries: `oniguruma` (BSD-2-Clause), `vscode-oniguruma` (MIT), `emscripten` (MIT OR NCSA) and `musl` (MIT), each with the licence file from its own repository at that version (musl's `COPYRIGHT` as Emscripten 3.1.21 carries it). Emscripten's LLVM compiler-rt builtins may also be linked in; their Apache-2.0 licence's LLVM exception waives the notice for code compiled into an object form, so they get no entry. The carrier check reads pnpm's production list.

Added after the group 1 review (12/17/2026): 19 grammar and theme entries, carried by `@shikijs/langs@4.6.1` or `@shikijs/themes@4.6.1`. `microsoft/vscode` (MIT) for the grammar files themselves; from the VS Code manifests, `microsoft/TypeScript-TmLanguage` (TypeScript, TSX and JavaScript), `dotnet/csharp-tmLanguage`, `microsoft/vscode-css`, `worlpaker/go-syntax`, `redhat-developer/vscode-java`, `microsoft/vscode-JSON.tmLanguage`, `microsoft/vscode-markdown-tm-grammar`, `MagicStack/MagicPython`, `dustypomerleau/rust-syntax`, `jeff-hykin/better-shell-syntax` and `microsoft/vscode-mssql` (all MIT), and `textmate/diff.tmbundle`, `html.tmbundle`, `javascript.tmbundle` and `markdown.tmbundle` (the TextMate bundle licence: "Permission to copy, use, modify, sell and distribute this software is granted", permissive); `textmate/toml.tmbundle` and `yaml.tmbundle`, which `tm-grammars` takes straight from TextMate and lists with no licence, carry the same bundle licence in their `README.mdown`; `primer/github-vscode-theme` (MIT) for both themes. One to note: `redhat-developer/vscode-java` is EPL-2.0 as a repository, but its Java grammar file states it comes from `atom/language-java` and "is therefore licensed under MIT", and VS Code's manifest records it as MIT with `atom/language-java`'s MIT text and `java.tmbundle`'s licence, which is the text the entry carries. `tm-grammars`' and `tm-themes`' own conversion work is by Shiki's author under MIT, already covered by the `@shikijs/*` licence texts.

## Global Constraints

- **CSP**, exactly: `default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue`.
- **No** `style` attribute, inline `<style>`, new Trusted Types policy, Web Worker, HTML sink or `eval`. Token colours only as `ao-tk-<n>` classes in one constructed sheet; CSS variables `--code-light` and `--code-dark`.
- **Dependency:** `shiki`, one exact version (4.6.1 on 12/17/2026, or the newest 4.x at group 1), in `dependencies`. Imported only by `web/src/code/shiki.ts`.
- **Themes:** `github-light-default` and `github-dark-default`.
- **Languages:** the 16 of D10 (plus the TSX grammar), their aliases and extensions.
- **Colouring caps:** 65,536 bytes (UTF-8) or 2,000 lines per view (per patch for diffs); 1,000 characters (JavaScript length) per line.
- **Block caps:** `source` and `patch` at most 262,144 bytes (UTF-8) and 5,000 lines; `language` 1–40 code points; `title` 1–200 code points; all more than white space. Page: 512 KiB, 300 blocks.
- **Folding:** 20 lines of code (in diffs, context, removed and added lines); "Show all N lines" and "Show first 20 lines"; a mixed run folds at the same pair on both sides; files six onward collapsed when there are more than five.
- **Width:** code and diff views take the whole width of their box at every column width (`widen-page-column`); text keeps `text-max`.
- **Markers:** "N unchanged lines", "1 unchanged line"; "N more removed lines", "1 more removed line" (a folded mixed run).
- **Report events:** `filled` once per fill (clears the selection); `recoloured` after a late recolour (keeps it).
- **Copy:** "Copied" or "Copy failed" for 2 seconds.
- **Timings:** engine and themes start at idle, 1,000 ms timeout; grammars load on first use; a report waits at most 3,000 ms for colour, then emits `recoloured` after any later recolour.
- **Attributes:** `data-ao-ui` (out of anchors), `data-ao-code` (code host), `data-ao-fold` (fold wrappers and collapsed file bodies), `data-ao-highlighter` on the root element (`loading`, `ready`, `failed`), `data-ao-colour` on each view (`pending`, `done`), `data-n` and `data-o` (line numbers).
- **Comment highlights:** `::highlight(ao-comment)` draws `ink` on `highlight`.
- **Diff marks:** the patch's own `+`, `-` or space, as page text; ASCII only.
- **Tokens:** `diff-added` and `diff-removed`, both modes; contrast pairs gain 4 (`ink` and `muted` on each tint): 52 → 56 on `main` at planning, recounted after task 0.1 merges `widen-page-column`.
- **Unchanged:** `page_load_p95_under_200ms` (its page now holds a fence), `web_src_has_no_html_sinks`, `tables_and_code_use_the_whole_column`, `text_keeps_its_width_in_a_wide_column` and `laptop_layout_unchanged` (locators updated only), every existing anchor and report test.
- **Clean room:** nothing from It's source, binary or repository.

## Interfaces per Task Group

### Group 1: Highlighter Seam, Adapter, WebAssembly and CSP

- **Consumes:** `CSP` in `shell.rs`; `main.ts`'s mount.
- **Produces:**
  - `web/src/code/highlight.ts` (the seam; no Shiki import):
    ```ts
    export interface Token {
      /** The token's text. A line's tokens join to exactly the line, without its line break. */
      readonly text: string
      /** `#rrggbb` in the light theme; absent for plain text. */
      readonly light?: string
      /** `#rrggbb` in the dark theme; absent for plain text. */
      readonly dark?: string
      /** Font style bits: 1 italic, 2 bold, 4 underline. */
      readonly style?: number
    }
    export type TokenLine = readonly Token[]
    export interface Highlighter {
      /** The language id a fence word, block language or alias names, in any case; undefined if unknown. */
      language(name: string | undefined): string | undefined
      /** The language id for a file path, by its extension; undefined if unknown. */
      languageForPath(path: string): string | undefined
      /** Loads the language's grammar once; true when it can be highlighted, false if unknown or its load failed. Never rejects. */
      prepare(language: string): Promise<boolean>
      /** `code` split on "\n" into lines of tokens; undefined if the language is unknown, not prepared, or highlighting fails. Never throws. */
      highlight(code: string, language: string): TokenLine[] | undefined
    }
    export interface AdapterOptions { maxLineChars: number }
    export type Load = (options: AdapterOptions) => Promise<Highlighter>
    export type HighlighterState =
      | { status: 'loading' }
      | { status: 'ready'; highlighter: Highlighter }
      | { status: 'failed' }
    export const LIMITS: { readonly bytes: 65_536; readonly lines: 2_000; readonly lineChars: 1_000 }
    /** Reactive; views read it. */
    export const highlighterState: Readonly<ShallowRef<HighlighterState>>
    /** Starts loading the engine and themes once (later calls do nothing); `load` defaults to the Shiki adapter. Sets `data-ao-highlighter`. */
    export function startHighlighter(load?: Load): void
    /** Resolves with the highlighter when ready, undefined when failed or after `timeoutMs`. */
    export function whenSettled(timeoutMs: number): Promise<Highlighter | undefined>
    /** Resolves once the engine is settled and each named language, and the language of each path's extension, is prepared or refused, or after `timeoutMs`, whichever is first. Never rejects. */
    export function whenReadyFor(languages: readonly string[], paths: readonly string[], timeoutMs: number): Promise<void>
    /** The seam's call: undefined (uncoloured) past LIMITS, else the adapter's result. */
    export function highlightCode(h: Highlighter, code: string, language: string): TokenLine[] | undefined
    ```
  - `web/src/code/shiki.ts` (the adapter): `export const THEMES = { light: 'github-light-default', dark: 'github-dark-default' } as const`; `export const LANGUAGES: readonly { id: string; aliases: readonly string[]; extensions: readonly string[]; grammar: () => Promise<unknown> }[]`; `export const loadShiki: Load`. Built on `createHighlighterCore` from `shiki/core` with `langs: []`, `createOnigurumaEngine(import('shiki/wasm'))`, `loadLanguage` in `prepare`, `codeToTokens` with `themes: { light, dark }` and `tokenizeMaxLineLength`; a token whose theme rule has a background and a foreground unreadable without it comes back without colours (D13).
  - `web/src/main.ts`: `startHighlighter()` at idle after mount.
  - `scripts/release/embedded/` and `notices.sh`'s Embedded Components (D25).
  - `CSP` in `shell.rs`, `crates/agent-office/tests/browser_api.rs` and `web/e2e/live.spec.ts`.

### Group 2: Code View, Colours, Copy, Show All and Markdown Fences

- **Consumes:** `highlighterState`, `highlightCode`, `Token`.
- **Produces:**
  - `web/src/code/colours.ts`: `export function colourSheet(): CSSStyleSheet` (one per app); `export function tokenClass(token: Token): string | undefined` (registers `ao-tk-<n>` on first use); `export function adoptColours(target: Document | ShadowRoot): void`.
  - `web/src/code/lines.ts`: `export const FOLD_AT = 20`; `export interface SourceLine { text: string; brk: boolean }` (`brk`: the line ends in `\n`); `export function splitLines(code: string): SourceLine[]` (joined `text + (brk ? '\n' : '')` equals `code`); `export function foldAt(count: number): number | undefined` (20 when `count > 20`).
  - `web/src/code/unfold.ts`: `export const UNFOLD_EVENT = 'ao-unfold'`; `export function unfoldTouched(root: ParentNode, ranges: readonly Range[]): void` (dispatches `ao-unfold` on each `[data-ao-fold]` element a range touches).
  - `web/src/code/CodeView.vue`: props `{ code: string; language?: string; title?: string; numbers: boolean; interactive: boolean; onColoured?: () => void }`. DOM: a wrapper `div.code-view[data-ao-colour]`; `title` and the Copy bar marked `data-ao-ui`; `pre > code` with one `span.code-row[data-n]` per line (display block), tokens as `span.code-token.ao-tk-<n>`; rows 21 onward in one `span.code-fold[data-ao-fold]` with `hidden="until-found"`, opened by `beforematch` or `ao-unfold`; the Show All toggle marked `data-ao-ui`. The rows are built with a render function (`h()`), as `Markdown.ts` builds its elements, because Vue keeps whitespace inside `<pre>` and a template's formatting would add text. With `interactive` false: no listeners, controls `disabled` and out of the tab order.
  - `web/src/code/code.css`: the code view's styles from `--ao-*` properties and `--code-light` / `--code-dark`; imported by the app and adopted (as `?inline`, a constructed sheet) by report shadow roots.
  - `web/src/text/Markdown.ts`: `case 'code'` draws `CodeView` with the info string's first word, `numbers: false`, `interactive` from a new optional `Markdown` prop `interactive` (default true; previews pass false).
  - As built (12/17/2026): previews pass false by context rather than through every page component. `PagePreview` calls `provideStill()` (`web/src/preview/scope.ts`, beside `provideIdScope`), and a `Markdown` field whose `interactive` is left out is still under it (`useStill()`), so the 13 components that draw Markdown need no new prop. The Show All toggle sits in a `div.code-more[data-ao-ui]` under the code, and the Copy bar's polite status is inside the bar. A numbered view carries `data-digits` (the line count's digits) so CSS can size the gutter without a `style` attribute.

### Group 3: Report Fences and Anchor Safety

- **Consumes:** `CodeView`, `whenReadyFor`, `adoptColours`, `unfoldTouched`, `code.css`.
- **Produces:**
  - `web/src/report/sanitize.ts`: `SanitizeOptions.code?: boolean`; `export function codeFence(host: Element): { language?: string; text: string } | undefined`; hosts are `div[data-ao-code]`.
  - `web/src/report/anchor.ts`: rejects `[data-ao-chart]` and `[data-ao-ui]` subtrees in counting, in `anchorOf`'s ends and in highlights.
  - `web/src/report/ReportBody.vue`: adopts `[reportSheet, codeSheet, colourSheet]`; renders a view into each code host; emits `filled` per D14, and `recoloured` after any later recolour.
  - `web/src/report/ReportView.vue`: after painting on `filled` or `recoloured`, calls `unfoldTouched` (D15); `recoloured` keeps the selection (D14).
  - `web/src/report/report.css`: `::highlight(ao-comment)` gains `color: var(--ao-ink)` (D13).

### Group 4: Diff Parser and Diff View

- **Consumes:** `highlightCode`, `Highlighter.languageForPath`, `CodeView` (fallback), `tokenClass`, `splitLines`.
- **Produces:**
  - `web/src/code/patch.ts`:
    ```ts
    export type LineKind = 'context' | 'removed' | 'added'
    export interface PatchLine {
      kind: LineKind
      /** The line as written, mark and line break included. */
      raw: string
      /** Old and new line numbers; absent on the side the line isn't on. */
      old?: number
      new?: number
      /** A following "\ No newline at end of file" line, as written. */
      noNewline?: string
    }
    export interface Hunk {
      header: string // the "@@" line as written
      oldStart: number; oldCount: number; newStart: number; newCount: number
      /** Unchanged lines between the previous hunk (or line 1) and this one. */
      gapBefore: number
      lines: PatchLine[]
    }
    export interface PatchFile {
      /** This file's part of the patch, exactly (what Copy writes). */
      raw: string
      /** Its header lines as written. */
      headerLines: string[]
      oldPath?: string; newPath?: string
      status: 'added' | 'deleted' | 'modified' | 'renamed' | 'copied' | 'mode' | 'binary'
      added: number; removed: number
      hunks: Hunk[]
      /** Blank lines after this file, before the next one; part of `raw`. */
      blankAfter: string
    }
    export interface Patch {
      preamble: string
      files: PatchFile[]
      /** Blank lines after the last file. */
      trailer: string
    }
    export function parsePatch(text: string): Patch | undefined
    /** A hunk's lines grouped into context rows and runs of changes (removed, then added). */
    export type HunkPart = { kind: 'context'; line: PatchLine } | { kind: 'change'; removed: PatchLine[]; added: PatchLine[] }
    export function hunkParts(hunk: Hunk): HunkPart[]
    ```
  - `web/src/code/diffColour.ts`: `export function colourHunk(h: Highlighter, hunk: Hunk, language: string): Map<PatchLine, TokenLine> | undefined` (D11).
  - `web/src/code/DiffView.vue`: props `{ patch: string; title?: string; interactive: boolean; onColoured?: () => void }`; wrapper `div.diff-view[data-ao-colour]`; falls back to `CodeView` with language `diff` when `parsePatch` returns undefined; fold wrappers and collapsed file bodies carry `data-ao-fold`.
  - `web/src/code/patch.ts` also: `export interface FoldPoint { part: number; removed: number; added: number }` and `export function diffFoldAt(parts: readonly HunkPart[][]): FoldPoint | undefined` (D8: undefined for 20 lines of code or fewer; otherwise the part where line 20 falls and how many of its removed and added lines show).
  - `Markdown.ts` and `ReportBody.vue`: `diff` and `patch` fences draw `DiffView`; `ReportBody`'s first-fill wait passes each diff host's file paths, from `parsePatch`, to `whenReadyFor` (D14).
  - `DESIGN.md` and `theme.css`: `diff-added`, `diff-removed`.
  - As built (12/17/2026):
    - `FoldPoint.part` counts parts over all the file's hunks in order (`parts.flat()`). The fold point's hunk header and gap marker fold with it when no line of that part shows.
    - `patch.ts` also exports `isDiffFence(language)` (`diff` or `patch`, any case; used by `Markdown.ts` and `ReportBody.vue`) and `languagePath(file)` (the new path, or the old one for a deleted file, D11). `patch.ts` also exports `lineMark(line)` (its first character, or nothing for an empty context line) and `lineCode(line)` (a line without its mark and line break), which `diffColour.ts` and `DiffView` use. `highlight.ts` exports `withinLimits(code)`, the bytes and lines caps, which `DiffView` checks on the whole patch.
    - `DiffView` takes an optional `title`, drawn above the files in a `data-ao-ui` bar. The per-file pieces: `div.diff-head[data-ao-ui]` (the toggle `button.diff-toggle` holding the path, `span.diff-counts`, Split, Copy), `span.diff-headers[hidden]` (the raw header lines), `div.diff-body[data-ao-fold]` (plain `hidden` when collapsed, opened on `ao-unfold`) holding `pre.diff-pre` and the Show All bar. Rows are `span.diff-row.diff-<kind>` with `data-o`/`data-n`, the mark in `span.diff-mark`; a context line is `span.diff-ctx` (its row, then the `data-ao-ui` copy, `aria-hidden`); a run is `span.diff-run` holding `span.diff-old` and `span.diff-new`. The "more removed" marker and the fold wrappers carry Vue keys, so opening a fold removes the marker without re-creating the rows' text nodes.
    - The light tints come out at `#FBFFFB` and `#FFFEFE`, as D12 foresaw: `github-light-default`'s comment grey (`#6e7781`, 4.55:1 on white) leaves room for no visible red tint at 4.5:1, so in light the edge and the mark carry the change. Dark: `#122C21` and `#3A1820`.
    - `data-digits` (the widest line number's digits, for the gutters) has CSS up to 5, enough under the 5,000-line cap.
    - After the T3 branch review, the diff view minors:
      - `data-digits` counts the last line a hunk shows (`start + count - 1`, not one past it), and CSS covers 6 and 7 digits (`gutters_fit_line_numbers_past_99999`).
      - A collapsed file carries `diff-collapsed`; the last one's header rounds its bottom corners (`collapsed_files_say_so_on_the_file`).
      - Paths with `diff.mnemonicPrefix` prefixes (`i/`, `w/`, `c/`, `o/`) lose their one-letter prefix on both the `diff --git` line and the `---`/`+++` lines, so they read as one file, not a rename (`mnemonic_prefixes_are_stripped`). A `--no-prefix` diff of a file under a one-letter directory now loses that directory from its path, as `a/` and `b/` directories already did.
      - `data-ao-colour` goes back to `pending` at the start of every colour run in both views (`colour_goes_pending_at_each_run`).
    - After the T3 branch review: Copy writes a file's patch with a final line break when it lacks one. Marked drops a fence's last line break, so the last file of a Markdown fence copied without it, and `git apply` refused the copy. The page text is unchanged, so anchors still count the patch as written (`copied_patch_ends_in_a_line_break`, which runs `git apply --check` on the copy, and `copy_puts_the_file_patch_on_the_clipboard`).

### Group 5: Service Validation and Blocks in the UI

- **Consumes:** `CodeView`, `DiffView`.
- **Produces:**
  - `crates/ao-core/src/shapes.rs`: `content_block!(CodeBlock { language: String, source: String, title: Option<String>, })`, `content_block!(DiffBlock { patch: String, title: Option<String>, })`, both in `objects_only!`; `Block::Code(CodeBlock)`, `Block::Diff(DiffBlock)` with their match arms; `parse_block` arms `"code"` and `"diff"`; `BlockWalk` checks (D9); `pub const MAX_CODE_BYTES: usize = 256 * 1024; pub const MAX_CODE_LINES: usize = 5_000; pub const MAX_LANGUAGE_CHARS: usize = 40;` and the `title` check reusing `MAX_LABEL_CHARS`.
  - `web/src/pages/shapes.ts`: `export interface CodeBlock { type: 'code'; id?: string; showIf?: ShowIf; language: string; source: string; title?: string }`, `export interface DiffBlock { type: 'diff'; id?: string; showIf?: ShowIf; patch: string; title?: string }`, both in `ContentBlock`.
  - `web/src/blocks/items.ts`: `export function isContentBlock(block: Block): block is ContentBlock`, used by `showIf.ts`, `values.ts`, `BlocksPage.vue` and `BlockList.vue`.
  - `web/src/blocks/CodeBlock.vue` (`CodeView` with `numbers: true`) and `DiffBlock.vue`.
  - As built (12/17/2026):
    - `isContentBlock` narrows to `LeafContent` (`Exclude<ContentBlock, GroupBlock>`, exported beside it), not `ContentBlock`: it is false for `group`, and a guard to `ContentBlock` would let TypeScript drop `group` from the false branch. Groups are still told apart by `block.type === 'group'`, as before.
    - Both blocks take `interactive` from the blocks context, so a preview draws them still. Line counting in `shapes.rs` is one per `\n` plus one, with a final `\n` not counted, so `"a\n"` times 5,000 is 5,000 lines.
    - After the group 5–6 review: a file whose header names no path is labelled "unnamed file" (its path and its code's name, "Diff of unnamed file"), and a `diff --git` file whose paths can't be read at all is no file, so the patch falls back to code rather than showing "Empty file added". `CONTENT_TYPES` is an object that `satisfies Record<LeafContent['type'], true>`, so a new content type that isn't listed fails to build.
    - Global buttons centre their content, so `.diff-toggle` now starts its chevron and path at the left (a group 4 miss, found drawing the block; `split_uses_the_whole_column` checks it).

### Group 6: Skill and Architecture Docs

- **Consumes:** the block shapes and limits of groups 4 and 5.
- **Produces:** `SKILL.md`'s type table and Block Pages rows for `code` and `diff`, a Code and Diffs section; `examples/blocks.data.json` with one `code` and one `diff` block.
  - As built (12/17/2026): `skill_covers_code_and_diffs` checks the 16 language names of D10 (TSX is a grammar, not a language) in the Code and Diffs section, and the 64 KiB and 2,000-line colour limits beside the block limits. The Code and Diffs section also says an HTML report's code stays plain. `block_page_draws_every_block_type`'s set of block types drawn from the worked example gains `code` and `diff`. The Known Gaps recheck (6.3) found nothing to add: the near-white light tints (D12), plain code in HTML reports and the patch fallbacks are recorded choices, not accidents.

## Review Focus

- **The CSP and the engine (group 1, T3):** the string is exact in all three copies and the spec; `eval` and `new Function` still fail; nothing creates a Trusted Types policy or a Worker; only `shiki.ts` imports Shiki; no `codeToHtml` or `codeToHast`; a failed load leaves code plain and logs once.
- **Agent text into the DOM (groups 2–4):** code, patches, titles and languages only ever become text nodes; no `style` attribute anywhere; class names come from our counter, never from agent text or theme data.
- **The sanitiser (group 3, T3):** only fences are marked, by element while walking, never by attribute; a forged `data-ao-code` or `class` makes nothing; chart marking is unchanged; HTML reports unaffected.
- **Anchors (groups 3 and 4):** the anchor walker's text over a view is exactly the fence's text, in both diff layouts, folded or open; diff marks are text and line numbers CSS; every added part is `data-ao-ui` or CSS; `filled` comes after colour or the timeout, and again after a late recolour; a stale fill's wait does nothing; a highlight on folded lines opens them.
- **The parser (group 4):** counts must match; no quadratic work on a 5,000-line patch; the fallback path never throws.
- **Service checks (group 5):** byte counts are UTF-8, line counts follow D9, paths name the field, nothing is partly written.
- **Accessibility (groups 2 and 4):** axe in both modes with colours applied (every axe check waits for the highlighter to settle and no view to be `pending`); code under a comment highlight in `ink`; toggles carry `aria-expanded` or `aria-pressed`; Copy announces politely; focus marks; nothing moves focus or scrolls on its own.
- **Licences (group 1):** both embedded components are in the notices, with their texts.
- **The sink scan:** `no-html-sinks.test.ts` flags any `\bsrc\b` outside its allowed files, so new files must not write the word `src` (paths in comments included).

## Assumptions

- The owner's browser is Chromium-family, as the e2e suite is: `hidden="until-found"` and `beforematch` work there; other browsers get plain `hidden` (D8).
- The page is served from `127.0.0.1`, a secure context, so `navigator.clipboard.writeText` works after a click.
- Agents paste `git diff` output unchanged; a patch edited by hand may fail to parse and show as code.
- Code past 64 KiB or 2,000 lines is rare on a page meant for reading, and reads well enough plain.
- Shiki's `-default` themes keep their colours across 4.x patch releases; a change fails `code_theme_meets_contrast`.

Planning decisions the owner accepted as assumptions on 12/17/2026 (review round 1), each in its decision:

- Theme ids `github-light-default` and `github-dark-default`, not `github-light` and `github-dark`, which fail 4.5:1 (D13).
- Colours as `ao-tk-<n>` classes in one constructed stylesheet, not `style.setProperty` (D4).
- Fences have no line numbers; `patch` fences draw the diff view like `diff` ones; HTML reports stay uncoloured; a `code` block with language `diff` is a code view, not the diff view (D19).
- The 1,000-character line cap (D10), the 3-second report wait and idle start (D14).
- A gap marker above a first hunk that starts after line 1 (D6); every diff file has a collapse toggle (D8). The fold rule itself changed in review round 1 (D8).
- One content-block list in the UI (D22).
- Highlighting on the main thread (D21).
- `data-ao-highlighter` on the root element for tests to wait on (D14).
- Show All toggles both ways ("Show first 20 lines"); Copy reads "Copied" or "Copy failed" for 2 seconds (D8, D17).

## Risks / Trade-offs

- [The highlighter starts slowly: the engine and two themes at startup, then a grammar per language on first use] → The engine starts at idle after the first draw, grammars load only when a view needs them, code shows plain first, a report waits at most 3 seconds before painting comments and repaints after any later colour, and `page_load_p95_under_200ms` must pass unchanged with a fence on its page.
- [Colours outside the token system] → A recorded exception, named in one setting; `code_theme_meets_contrast` checks every theme colour against the code ground and tints in both modes; axe runs over coloured code and diffs; the tints and every control stay tokens.
- [`'wasm-unsafe-eval'` widens the CSP] → It lets a page compile WebAssembly from bytes a script supplies. Scripts still come only from `'self'`, JavaScript eval stays off, Trusted Types and the sanitiser are unchanged, so an attacker would first need script execution, which those already block. `wasm_compiles_and_eval_stays_blocked_under_the_csp` checks the line holds.
- [Regex slowdown on huge input, as Prism-style highlighters suffer from catastrophic backtracking; Oniguruma grammars can too] → Caps of 64 KiB, 2,000 lines and 1,000-character lines, Shiki's per-line tokenize time limit, one view per task with yields between, and `highlights_2000_lines_within_budget`. A pathological grammar and input can still stall a tab for seconds; a Worker would remove that but needs a second CSP change (D21).
- [Light diff tints are faint] → The light theme's comment colour forces them near white; the `working` and `danger` edges and the `+` and `-` marks carry the signal (D12).
- [A view that adds counted text would move anchors] → `data-ao-ui`, CSS line numbers, the exact-text tests, and Review Focus.
- [A large block makes a large DOM: 5,000 rows and tens of thousands of token spans, folded lines included] → The page's 512 KiB cap bounds it; folded content is `content-visibility: hidden` and costs no layout.
- [Split rows drift out of line when one side scrolls or wraps] → No wrapping in Split and one row height; `split_toggle_shows_old_and_new_side_by_side` checks row tops.
- [Oniguruma's and vscode-oniguruma's licences travel inside the WebAssembly, not as packages] → D25's hand list, its carrier check, and `notices_name_oniguruma_and_vscode_oniguruma`.
- [Find in page by text fragment runs before the view draws] → The page draws from local data on load; if Chromium matches the `#:~:text=` fragment before the rows exist, `find_in_page_reveals_a_folded_line` navigates to the same URL again once the page has drawn, never falling back to `window.find`, which isn't the browser's find in page.
- [Another session's work collides on shared files] → Ordering and Overlap.

## Migration Plan

- No schema change and no migration: block data is stored as published, and old pages simply gain colour.
- Going back a release isn't clean, so this change fails forward, as the repo does. Corrected after the T3 branch review, which found the earlier "loses only colour" wrong: an older build's `parse_block` refuses the unknown `code` and `diff` types, and since answers re-parse the stored page data (`parse_data`), it rejects every answer on a block page that holds one, and its UI drops those blocks from the page. Pages without them, and code in Markdown, only lose colour. The CSP reverts cleanly: an older build serves its own CSP without `'wasm-unsafe-eval'` and needs none.
- After merge, with the owner's yes: install the release and run the hands-on check (`tasks.md`, Workflow Follow-Up).

## Ordering and Overlap

Checked 12/17/2026. This branch was cut from `29db631`. `origin/main` is now `7396bb9`: `add-menu-bar-app` merged as PR 8 and is archived. `widen-page-column` (branch `feat/widen-page-column`, not yet pushed) merges before this change's code, by the owner's order.

- **`widen-page-column` (lands first).** It changes six files this change also changes: `DESIGN.md` (Layout tokens; this change adds Code, Diffs and the tints), `web/src/app.css` (the text caps; this change adds the views to `.md > :not(…)` and moves fences off `.md pre`), `web/src/report/report.css` (text caps and the chart cap; this change adds the highlight's `color`), `web/src/theme.css` (layout tokens; this change adds the tints), `web/src/design/tokens.test.ts` (`design_md_has_layout_tokens`; this change adds code tests and pairs) and `docs/roadmap.md` (its own row). Its risks note expects the second to merge `main` in. Task 0.1 waits for its merge, then merges `origin/main` before any code, so every group builds on the wide column and only this planning commit's roadmap row can conflict. This change then updates its layout tests (read at its `fbc2a75`): the locators that find fences as `pre` move to the views: plan code `.plan-section .md > pre` → `.plan-section .md > .code-view` (in `tables_and_code_use_the_whole_column` and `laptop_layout_unchanged`), draft code `.draft .draft-text > pre` → `.draft .draft-text > .code-view` (both tests), report code `pre` → `[data-ao-code]`, and the report's `details pre` → `details [data-ao-code]`. `tables_and_code_use_the_whole_column`, `text_keeps_its_width_in_a_wide_column` and `laptop_layout_unchanged` must pass (task 2.4).

- **`add-menu-bar-app` (merged)** changed all six files the request named as shared: `DESIGN.md`, `docs/guide.md`, `docs/roadmap.md`, `plugin/skills/agent-office/SKILL.md`, `web/src/app.css` and `web/e2e/a11y.spec.ts`, among 121 files. It also changed `openspec/specs/browser-ui/spec.md`, removing the Settings requirements, none of which this change modifies. It touched none of `shell.rs`, `shapes.rs`, `web/src/report/`, `Markdown.ts`, `web/src/design/`, `main.ts` or `web/package.json`. The request expected it unpushed, with whichever branch merged second resolving the shared files by hand; it has merged, so this branch is second. Task 0.1 merges `origin/main` with one merge commit before any code, so this planning commit's roadmap row is the only thing to reconcile, and every group builds on the menu bar app.
- **`docs/roadmap.md`:** this planning commit edits only the Code and Diff Blocks row, which `main` didn't change; the merge is expected to be clean.
- **Other branches:** task 0.1 lists `git branch -r` and open PRs and records any that touch `shell.rs`, `sanitize.ts`, `anchor.ts`, `Markdown.ts`, `shapes.rs` or `tokens.test.ts`.
- **No migration**, so the schema-number hazard doesn't apply.

Task 0.1, 12/17/2026: `widen-page-column` merged to `main` as PR 10 (`d43eda2`). This branch merged `origin/main` at `d43eda2` in one merge commit (`3a72f5d`); the only conflict was the roadmap row, resolved to this branch's link and status plus `main`'s "wider page column (done)" dependency. `PAIRS` in `tokens.test.ts` still has 52 entries on `main`, so the 52 → 56 figure stands. `git branch -r` lists only `origin/main` and `gh pr list` shows no open PR, so no other branch touches `shell.rs`, `sanitize.ts`, `anchor.ts`, `Markdown.ts`, `shapes.rs` or `tokens.test.ts`.

Task 7.2, 12/17/2026: after `git fetch`, `origin/main` is still `d43eda2`, already in this branch (`git merge-base --is-ancestor origin/main HEAD` succeeds), so no merge was needed and the Acceptance run of task 7.1 stands.

## Open Questions

None. The owner answered the three on the plan page (v1) and approved the plan on 12/17/2026:

1. **An unparseable patch** (D18) is drawn as code coloured by the diff grammar.
2. **Changed rows keep the 3 px edge** (D12).
3. **Code sits on `surface` with a 1 px `line` edge** (D13), Markdown fences included.

## Baseline

Task 0.2, 12/17/2026, at `3a72f5d` (the merge of `origin/main` `d43eda2`), on Apple silicon. Every Acceptance command passes; nothing fails that predates the branch.

| Command | Result |
|---|---|
| `cargo fmt --check` | Clean |
| `cargo clippy --all-targets -- -D warnings` | Clean |
| `cargo test --workspace` | 866 passed, 0 failed, 3 ignored |
| `pnpm --dir web typecheck` | Clean |
| `pnpm --dir web test` | 288 passed in 48 files (after `pnpm --dir web build`: `build.test.ts` reads `web/dist`) |
| `pnpm --dir web build` | `index-*.js` 395.99 kB (132.30 kB gzip), `index-*.css` 40.02 kB |
| `pnpm --dir web e2e` | 220 passed |
| `pnpm --dir web design:lint` | 0 errors, 16 warnings, 1 info |
| `sh scripts/docs/check-links.sh` | No broken link |
| `sh scripts/release/notices.sh --check` | Current |
| `sh scripts/release/test.sh` | 36 passed |
| `openspec validate add-code-blocks --strict` | Valid |

### Acceptance Run

Task 7.1, rerun 12/17/2026 after the T3 branch review's fixes, at `f1164a7`, on Apple silicon. Every Acceptance command passes. After the confirmation pass's fix (`98ee189`), the web checks ran again and pass: `pnpm --dir web test` 375 passed in 58 files, typecheck clean, the build `index-*.js` 424.80 kB (141.16 kB gzip), the code and a11y specs 41 passed, and the full `pnpm --dir web e2e` 258 passed with `page_load_p95_under_200ms` at p95 86.1 ms. (The first run, at `8b87b16` before that review, also passed: 871 Rust tests, 363 web unit tests, 253 e2e tests.)

| Command | Result |
|---|---|
| `cargo fmt --check` | Clean |
| `cargo clippy --all-targets -- -D warnings` | Clean |
| `cargo test --workspace` | 871 passed, 0 failed, 3 ignored |
| `pnpm --dir web typecheck` | Clean |
| `pnpm --dir web test` | 374 passed in 58 files |
| `pnpm --dir web build` | `index-*.js` 424.67 kB (141.11 kB gzip), `shiki-*.js` 129.10 kB (42.02 kB gzip), `index-*.css` 46.64 kB |
| `pnpm --dir web e2e` (after `cargo build`) | 257 passed. `page_load_p95_under_200ms` gave p95 154.6 ms in the full run on a loaded machine (load average above 20); run alone it gave 89–91 ms against 83–86 ms for `1c1ab5f`, run alternately |
| `pnpm --dir web design:lint` | 0 errors, 16 warnings, 1 info (as at Baseline) |
| `sh scripts/docs/check-links.sh` | No broken link |
| `sh scripts/release/notices.sh --check` | Current |
| `sh scripts/release/test.sh` | 37 passed |
| `openspec validate add-code-blocks --strict` | Valid |

## Hands-On Check

Passed on 12/17/2026, on release `0.1.0-pre.883` (PR 11, merge commit 24ef89b), installed by the updater in auto mode. Checked in the in-app browser in a 1,600 px window, in light and dark mode, on two test pages that were deleted afterwards.

- **Report page.**
  - A 33-line Rust fence was coloured, folded after line 20, and opened with Show All.
  - A `diff` fence drew its file with +/− counts. Split put the old and new sides next to each other.
  - Copy gave the patch starting at `diff --git` and ending with a line break.
  - Both views reached `data-ao-colour="done"`.
- **Blocks page.**
  - A `code` block in TypeScript showed with line numbers and its title.
  - A two-file `diff` block drew each file. After Split, the new file's box scrolled and became a tab stop.
  - A patch with wrong hunk counts showed as code coloured by the diff grammar, as designed.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 (12/17/2026) | fresh plan reviewer | 7 material. (1) Ignored `widen-page-column`, which lands first: its text caps would squeeze the views, its layout tests locate `pre`. (2) The diff fold never cut a run, so new and deleted files never folded. (3) Diff marks described as CSS and as U+2212, though they are the patch's own text. (4) A recolour after the 3 s wait replaced text nodes under painted highlights, and D14 contradicted itself. (5) Theme colours under a comment highlight fail contrast (3.53:1 light, 3.68:1 dark). (6) A highlight inside folded lines never shows. (7) Oniguruma (BSD-2-Clause) and vscode-oniguruma (MIT) are in the WebAssembly but in no notice. Minors: D20's format, D19's text source, `pre` whitespace in the template, find via `window.find`, axe waits, boot cost, task 6.2's test file, D9's reason, a duplicated contrast scenario, group 4's tier, an interleaved `hunkParts` case, the Baseline task number, a heading's case. | (1) Context, Ordering and Overlap name it; task 0.1 waits for its merge; the views leave the text caps and take the whole column (D7, D13); new requirement Code and Diffs Use the Whole Column with `split_uses_the_whole_column`; its two layout tests must pass with updated locators. (2) D8 folds after 20 lines of code, mixed runs at the same pair on both sides; `diffFoldAt`; scenarios `new_file_of_300_lines_folds_at_line_20` and `mixed_run_folds_at_the_same_pair_on_both_sides`. (3) Marks are page text, ASCII `-` everywhere (Diff View, Diff Line Tints, D11, D12, D15). (4) D14 rewritten: `filled` again after any later recolour; `late_colour_repaints_comment_highlights`. (5) `::highlight(ao-comment)` draws `ink` (D13); `comment_highlight_draws_code_in_ink`. (6) `unfoldTouched` and `ao-unfold` (D15); `comment_on_folded_code_unfolds_its_view`. (7) D25: `scripts/release/embedded/`, a carrier check, `notices_list_embedded_components`, `notices_name_oniguruma_and_vscode_oniguruma`; task 1.6. Minors: all fixed, except D20, rechecked and kept (the base64 is gzip, `H4sI`), with `build_ships_no_wasm_file` added; grammars now load on first use; Contrast is MODIFIED (497 characters). Open Questions cut to the owner's three; the rest moved to Assumptions. |
| 2 (12/17/2026) | fresh plan reviewer | None. The reviewer confirmed D20 (gzip through `DecompressionStream` in 4.6.1). Minors: `laptop_layout_unchanged` also locates fences as `pre`; no stated way to keep highlights off view parts; an extra `filled` drops a selection in progress; a short side of a mixed run; hidden removed lines with no marker; a preview unfold that contradicted Code in Previews; a diff host's first wait ignored its files' languages; code in text-capped cards unstated; Emscripten and musl licences unchecked; `data-colour` lacked the `ao` prefix. | All fixed: every `pre` locator in `layout.spec.ts` moves to the views and `laptop_layout_unchanged` must pass; `[data-ao-ui]` highlight rules (`comment_highlight_skips_code_view_parts`); a `recoloured` event that keeps the selection (`late_colour_keeps_a_selection_in_progress`); min(side, ⌈r/2⌉) (`mixed_run_fold_shows_a_short_side_whole`); an "N more removed lines" marker (`mixed_run_fold_marks_hidden_removed_lines`); previews get no unfold listener; `whenReadyFor` takes paths; D7 states the card width; task 1.6 checks Emscripten and musl; `data-ao-colour`. |
| Group 1 (12/17/2026) | group reviewer | None. 6 minors, chiefly the embedded notices (the grammars and themes as their own entries, Emscripten and musl). Decided with it: keep the diff colours and drop only the background-only theme rules (`1cb1f36`). | Fixed in `da7e0c5`. |
| Group 2 (12/17/2026) | group reviewer | 1 material: a code box with a long line couldn't be scrolled from the keyboard (axe `scrollable-region-focusable`). 2 minors. | Fixed in `5b25778`: a focusable, named code box (`wide_code_scrolls_from_keyboard`). |
| Group 3 (12/17/2026) | group reviewer | None. 4 minors: the selection on recolour, `currentcolor` for highlights on view parts, unfolding only on `filled` and `recoloured`, and waits that left timers running. | Fixed in `e842514`. |
| Group 4 (12/17/2026) | group reviewer | 1 material: a hunk ending in a blank line was never coloured. 5 minors: Show All that did nothing, header-only files without a note, duplicate accessible names, trailing blank lines, the `data-digits` limit. | Fixed in `ddf1296`. |
| Groups 5–6 (12/17/2026) | group reviewer | None. 7 minors: the skill's long-line rule and style, a compiler-checked content list, an exact language check, the Group 4 interface, paths that can't be read, the page-size case. | Fixed in `8b87b16`. |
| T3 branch review (12/17/2026) | six reviewers and a verifier | Important: D21's yielding was never built (5 of 6), no fallback without `requestIdleCallback` (4 of 6), and a diff fence's Copy lost its final line break (1 of 6). Minors: the Migration Plan, the decision count and the proposal's Impact, diff gutters past 99,999, folds met only at their edge, comments on diff header lines, the seam's line cap and wording, two tests, a collapsed last file's corners, code boxes as tab stops, the skill's non-patch rule and fence warning, mnemonic prefixes, `data-ao-colour` on a new run, and this record. | Important, fixed: `41ccc1f`, `05909d5`, `ea2c9fc`. Minors, fixed in `e75bc10`, `03132b4` and `f1164a7`; comments on diff header lines are recorded as a known limit (D15, the guide) rather than changed. Confirmation pass: all 16 items closed; one new material (M1: Split didn't recheck the tab stop) and one minor (m1: timer clamping in the job queue), both fixed in "Recheck tab stops when content width changes". |
