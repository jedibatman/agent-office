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

All highlighting goes through one small interface our code owns, in `web/src/code/highlight.ts`: code and a language in, lines of tokens with a light and a dark colour out (Interfaces, Group 1). Only the adapter, `web/src/code/shiki.ts`, imports Shiki; a test fails if any other file does (`only_the_adapter_imports_shiki`). The limits of D10 are applied by the seam, so they hold whatever the adapter. Swapping to another highlighter, or to Shiki's JavaScript engine, rewrites only `shiki.ts`.

The language table (ids, aliases, extensions and each grammar's loader) lives in the adapter too, so adding a language is one line there.

Why: the owner asked for a seam instead of a spike, so the engine choice stays cheap to undo.

### D3. `'wasm-unsafe-eval'` in `script-src` (Owner, 12/17/2026)

The CSP becomes: `default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue`.

- It permits compiling WebAssembly only. JavaScript `eval` and `new Function` stay refused; `wasm_compiles_and_eval_stays_blocked_under_the_csp` proves both.
- Inline styles stay blocked: `style-src` is unchanged and no colour is written as markup or a `style` attribute (D4).
- Trusted Types stay, with the same two policies. No HTML sink is added; `web/src/no-html-sinks.test.ts` gains `codeToHtml` and `codeToHast` as sinks, so the adapter can only ask for tokens.

Why: Oniguruma runs as WebAssembly, and browsers refuse to compile WebAssembly under a `script-src` without this keyword.

Passed over: `'unsafe-eval'`, which would also allow JavaScript eval.

### D4. Colours Through Classes in One Constructed Stylesheet (Planning, 12/17/2026; Owner to Confirm)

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

### D8. Long Content Folds, and Folded Lines Stay in the DOM (Owner, 12/17/2026)

- A code view of more than 20 lines shows lines 1–20, then a toggle, "Show all N lines", which becomes "Show first 20 lines" (`aria-expanded`).
- A diff file folds the same way over its patch lines (hunk header lines and rows, not the raw file headers), but the fold falls on the first row boundary at or after line 20 that isn't inside a run of changes, so Split's pairs are never cut.
- In a diff of more than five files, files six onward start collapsed to their headers. Every file has a collapse toggle (`aria-expanded`).
- Folded lines are one wrapper element with `hidden="until-found"`, so find in page can reveal them; its `beforematch` event unfolds the view. Where the browser lacks `until-found` (checked with `'onbeforematch' in document.body`), the wrapper is plainly `hidden`. Collapsed files use plain `hidden`.

Why: comment anchors count text in the DOM; lines removed from the DOM would move every offset after them.

### D9. Block Shapes and Limits (Accepted Assumption, 12/17/2026)

- `code`: `language` (1–40 code points, more than white space, any value), `source`, `title?`.
- `diff`: `patch`, `title?`.
- Both are content blocks with the usual optional `id` and `showIf`; neither is an input.
- `source` and `patch` hold more than white space, and are each at most 262,144 bytes as UTF-8 and 5,000 lines. Lines count one per `\n` plus one, not counting a `\n` that ends the text. `title` is 1–200 code points, more than white space. Failures are `InvalidData` at the field's path, such as `blocks[3].source`, as other block limits are.
- They count toward the page's 300 blocks, and the page's 512 KiB, depth and node limits still apply.

Why: room for a large file or patch, while two of them still fit in a page.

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

Names match without regard to case; a fence's language is its info string's first word. TSX is a grammar, not a seventeenth language: `.tsx` files in diffs would otherwise colour wrongly as TypeScript.

Drawn uncoloured, never as an error:
- an unknown language, or none;
- code over 65,536 bytes (UTF-8) or 2,000 lines (for a diff, its whole patch);
- a single line over 1,000 characters (JavaScript string length), through Shiki's `tokenizeMaxLineLength`, while the lines around it colour. The line cap is the planner's addition, against minified files (Risks).

### D11. A Diff's Language and Whole-Run Colouring (Accepted Assumption, 12/17/2026)

Each file's language comes from its path's extension (the new path, or the old one for a deleted file). Within each hunk, the old side (context and removed lines, without their marks) and the new side (context and added lines) are each highlighted as one text, and the tokens mapped back to their rows; a context row takes the new side's tokens. So a string or comment that spans lines colours correctly. The `+`, `−` and space marks are never coloured. Hunks are highlighted separately, because the lines between them are missing.

### D12. Not by Colour Alone (Accepted Assumption, 12/17/2026; Edge by Planning)

- Every changed row keeps its `+` or `−` mark, drawn in `ink`.
- Added and removed rows sit on two new tokens, `diff-added` and `diff-removed`, defined in both modes. `ink`, `muted` and every theme foreground must meet 4.5:1 on them (`design_tokens_meet_contrast`, `code_theme_meets_contrast`).
- Because `github-light-default`'s comment grey is only 4.55:1 on white, the light tints must be very pale (relative luminance about 0.99). So each changed row also carries a 3 px left edge in `working` or `danger`, which already meet 3:1 on `surface`.
- The fold, Split, Copy and collapse controls, file headers and markers use existing tokens.

### D13. GitHub's Default Themes, Recorded as an Exception (Accepted Assumption 12/17/2026; Theme Ids by Planning, Owner to Confirm)

Code colours come from GitHub's light and dark themes, switching with the app's mode, as one setting (`THEMES` in `shiki.ts`). This is a recorded exception to the house rule that every colour is a design token (`add-block-pages` D6; `DESIGN.md` Colors).

The ids are `github-light-default` and `github-dark-default`, not Shiki's `github-light` and `github-dark`, which fail 4.5:1 (Context). The `-default` pair is what GitHub and VS Code's GitHub Theme extension ship today as "GitHub Light Default" and "GitHub Dark Default".

Guards:
- `code_theme_meets_contrast` computes every foreground the themes can draw against `surface`, `diff-added` and `diff-removed` in its mode, so a Shiki upgrade that changes a colour fails a test.
- Theme rules that set a background of their own (such as `invalid.illegal`) are drawn without colour, since the background is dropped; the test leaves those foregrounds out.
- Code views sit on `surface` with a 1 px `line` edge, everywhere, including Markdown fences, which today sit on `stripe`: the light theme's comment grey is 3.7:1 on `stripe`.
- axe runs over coloured code and diffs in both modes.

Passed over: `github-light-high-contrast` and `github-dark-high-contrast` (pass easily, but look unlike GitHub).

### D14. Loading in the Background; Reports Wait to Paint Comments (Accepted Assumption, 12/17/2026; Timings by Planning)

- `startHighlighter()` runs from `web/src/main.ts` after the app mounts, at idle (`requestIdleCallback` with a 1,000 ms timeout), so it never delays the first draw. It loads the engine, both themes and every grammar of D10 once.
- The seam's state is a Vue `shallowRef`: `loading`, then `ready` or `failed`. It also sets `data-ao-highlighter` on the root element to `loading`, `ready` or `failed`, which tests wait on.
- Every view draws plain at once and takes colours when the state becomes `ready`. Only colours change: the same text in the same monospace layout, so nothing moves.
- A report holding code draws it plain, waits for `whenSettled(3000)` (ready, failed, or 3 seconds), lets the views recolour, and only then emits `filled`, which paints comment highlights (`ReportView.vue`). So highlights are never built on text nodes about to be replaced. A newer fill cancels an older one's wait (a fill counter). A report with no code emits `filled` at once, as today. After a 3-second timeout the code stays plain for that fill; it colours on the next fill.
- If loading fails, the state is `failed`, every view stays plain, and an error is logged to the console once.

### D15. Anchors Don't Move (Accepted Assumption, 12/17/2026; Mechanism by Planning)

- **The code's own text is unchanged.** A view's rows hold the code's characters, line breaks included, as text nodes in order: joined, they are exactly the fence's text as drawn before this change. A diff view also keeps each file's raw header lines (`diff --git`, `index`, `---`, `+++` and the extended headers) as page text, in a `hidden` element in place, since they were part of the fence's text.
- **Everything the view adds is out of the count.** Line numbers are CSS (`::before { content: attr(data-n) }` with `user-select: none`), so they are neither text nodes nor copied with a selection. Titles, file headers, Copy, Show All, Split, collapse toggles, the unchanged-lines markers and Split's second copy of context lines are elements marked `data-ao-ui`; `anchor.ts` rejects them as it rejects chart hosts, a selection that starts or ends in one offers no Comment, and highlights don't paint there.
- **Layouts don't reorder text** (D7), and folding hides without removing (D8).
- `comment_anchor_on_report_code_keeps_its_offsets` and `diff_in_report_keeps_comment_offsets` build anchors from the plain fence text, as an old comment holds them, and check they land exactly.

`data-ao-ui`, `data-ao-chart` and `data-ao-code` can't come from agent markup: the sanitiser allows no data attributes.

### D16. Every Line Is Its Own Row (Accepted Assumption, 12/17/2026)

Code rows and diff rows are one element per line, carrying its line number(s) as data attributes (`data-n` in code; `data-o` and `data-n` in diffs), so owner request 3 can anchor a comment to a file and line. Which number a diff comment uses is left to request 3.

### D17. Copy (Accepted Assumption, 12/17/2026; Feedback by Planning)

Each code view and each diff file has a Copy button. A code view copies its code; a diff file copies its part of the patch exactly as given, from its first header line to the line before the next file's, so `git apply` takes it. The preamble (D18) is never copied. The button uses `navigator.clipboard.writeText`, reads "Copied" for 2 seconds, and a polite status says "Copied". A failed write reads "Copy failed" for 2 seconds.

### D18. Patch Parsing Rules (Planning, 12/17/2026)

`parsePatch(text)` reads lines split after each `\n`:
- **Files** start at `diff --git a/<old> b/<new>`, or, for `diff -u` output, at a `--- ` line followed by a `+++ ` line. Extended headers are read: `old mode`, `new mode`, `deleted file mode`, `new file mode`, `similarity index`, `dissimilarity index`, `rename from`, `rename to`, `copy from`, `copy to`, `index`, and `Binary files … differ`. `/dev/null` marks an added or deleted file. Paths in quotes are unquoted as git quotes them.
- **Hunks** are `@@ -a[,b] +c[,d] @@[ section]`; the counts default to 1. The lines that follow must match the counts exactly: `' '` context, `-` removed, `+` added, and `\ No newline at end of file` (which counts for neither side). A mismatch fails the parse.
- **A file with no hunks** (a mode change, a pure rename, a binary file) is a header only: "Binary file not shown", "Renamed without changes" or "Mode changed".
- **Text before the first file** (such as a commit message from `git show`) is the preamble, drawn as plain text above the files.
- **A `\r` before `\n`** stays in the line's text and is not drawn specially.
- **Anything else fails the parse**, and the whole patch draws as a code view in the `diff` language (coloured by its grammar, with Copy and Show All). The owner's rule was "plain text"; this is plain text with the diff grammar's colours, which still marks `+` and `-` lines. Owner to confirm.

### D19. Fences (Planning, 12/17/2026)

- **No line numbers on fences**, in Markdown fields or reports: the request asked for numbers on code blocks; fences are snippets inside prose.
- **`diff` and `patch` fences draw the diff view**, in Markdown fields and Markdown reports (owner, 12/17/2026, for `diff`; `patch` by planning).
- **A `code` block with language `diff`** draws as a code view with the diff grammar, not the diff view; the `diff` block is the way to ask for the view.
- **HTML reports stay uncoloured.** Their `class` is stripped, so the language isn't known, and charts already apply only to Markdown reports.
- **Report fences:** the sanitiser's `beforeSanitizeAttributes` hook notes a `pre` whose child `code` has exactly one class `language-<word>` (not `language-chart`), or no class, with its language and text; after sanitising each noted `pre` becomes an empty `div[data-ao-code]` host, and `codeFence(host)` returns `{ language?, text }`. `ReportBody.vue` renders a `CodeView` or `DiffView` into each host with Vue's `render()`, as it does charts.

### D20. The WebAssembly Ships Inside a JavaScript Chunk (Planning, 12/17/2026)

The adapter loads the engine with `createOnigurumaEngine(import('shiki/wasm'))`. That module holds the binary as base64 text, gunzips it with `DecompressionStream`, and calls `WebAssembly.instantiate`, with no fetch and no `eval`. Vite emits it as a hashed `.js` asset, which the service already serves.

Passed over: a `.wasm` asset with `instantiateStreaming`, which needs `application/wasm` added to `shell.rs`'s `content_type`, and Vite's `assetsInlineLimit: 0` and asset handling checked for it.

### D21. Highlighting on the Main Thread (Planning, 12/17/2026)

Views highlight on the main thread, one view per task, yielding between views (`setTimeout(0)` batches), within D10's caps.

Passed over: a Web Worker. Under `require-trusted-types-for 'script'`, `new Worker(url)` needs a Trusted Types policy to make the script URL, which is a second CSP change (`trusted-types dompurify vue <policy>`) beyond the owner's decision.

### D22. One Content-Block List in the UI (Planning, 12/17/2026)

`isContentBlock(block)` in `web/src/blocks/items.ts` replaces the four repeated lists (`items.ts`, `showIf.ts`, `values.ts`, `BlocksPage.vue`) and `BlockList.vue`'s content branch reads it too. Adding `code` and `diff` is then one change, and the next content type can't be missed in one place.

### D23. One Change, Groups Reviewed One by One (Accepted Assumption, 12/17/2026)

The work is one change, built in the groups of `tasks.md`, each reviewed on its own before the next starts, then a T3 branch review.

### D24. Docs (12/17/2026)

Per AGENTS.md "Keeping Docs Current", each in the group whose work it describes:
- `docs/architecture/security.md`: the CSP bullet names `'wasm-unsafe-eval'` and what it allows (group 1); Agent Text and Reports says code fences are recognised while DOMPurify walks the tree and drawn by the UI after sanitising, and that colours are classes in a constructed sheet (group 3).
- `docs/architecture/README.md`: the Web UI paragraph names `web/src/code/` (the seam, the adapter, the views) (group 1). Known Gaps: none expected; any found while building is added in its group.
- `THIRD-PARTY-NOTICES.md`: regenerated with `scripts/release/notices.sh` when `shiki` arrives (group 1).
- `DESIGN.md`: the Code component and the Colors exception (group 2); the Diffs component and the two tint tokens (group 4).
- `docs/guide.md`: code in pages (group 2), code in reports (group 3), diffs (group 4), the two blocks (group 5).
- `plugin/skills/agent-office/SKILL.md` and its block example (group 6).
- `docs/roadmap.md`: the row In progress at group 0; Done, with the Owner Requests item 2 note, at archive.
- No change to `docs/architecture/concepts.md` or the binding pages: no role, contract, rule or must-provide capability changes. The Owner UI still draws agent text as text and reports as sanitised markup.

## Global Constraints

- **CSP**, exactly: `default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue`.
- **No** `style` attribute, inline `<style>`, new Trusted Types policy, Web Worker, HTML sink or `eval`. Token colours only as `ao-tk-<n>` classes in one constructed sheet; CSS variables `--code-light` and `--code-dark`.
- **Dependency:** `shiki`, one exact version (4.6.1 on 12/17/2026, or the newest 4.x at group 1), in `dependencies`. Imported only by `web/src/code/shiki.ts`.
- **Themes:** `github-light-default` and `github-dark-default`.
- **Languages:** the 16 of D10 (plus the TSX grammar), their aliases and extensions.
- **Colouring caps:** 65,536 bytes (UTF-8) or 2,000 lines per view (per patch for diffs); 1,000 characters (JavaScript length) per line.
- **Block caps:** `source` and `patch` at most 262,144 bytes (UTF-8) and 5,000 lines; `language` 1–40 code points; `title` 1–200 code points; all more than white space. Page: 512 KiB, 300 blocks.
- **Folding:** 20 lines; "Show all N lines" and "Show first 20 lines"; files six onward collapsed when there are more than five.
- **Markers:** "N unchanged lines", "1 unchanged line".
- **Copy:** "Copied" or "Copy failed" for 2 seconds.
- **Timings:** highlighter start at idle, 1,000 ms timeout; a report waits at most 3,000 ms for colour.
- **Attributes:** `data-ao-ui` (out of anchors), `data-ao-code` (code host), `data-ao-highlighter` on the root element (`loading`, `ready`, `failed`), `data-n` and `data-o` (line numbers).
- **Tokens:** `diff-added` and `diff-removed`, both modes; contrast pairs 52 → 56 (`ink` and `muted` on each tint).
- **Unchanged:** `page_load_p95_under_200ms`, `web_src_has_no_html_sinks`, every existing anchor and report test.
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
      /** `code` split on "\n" into lines of tokens; undefined if the language is unknown or highlighting fails. Never throws. */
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
    /** Starts loading once (later calls do nothing); `load` defaults to the Shiki adapter. Sets `data-ao-highlighter`. */
    export function startHighlighter(load?: Load): void
    /** Resolves with the highlighter when ready, undefined when failed or after `timeoutMs`. */
    export function whenSettled(timeoutMs: number): Promise<Highlighter | undefined>
    /** The seam's call: undefined (uncoloured) past LIMITS, else the adapter's result. */
    export function highlightCode(h: Highlighter, code: string, language: string): TokenLine[] | undefined
    ```
  - `web/src/code/shiki.ts` (the adapter): `export const THEMES = { light: 'github-light-default', dark: 'github-dark-default' } as const`; `export const LANGUAGES: readonly { id: string; aliases: readonly string[]; extensions: readonly string[]; grammar: () => Promise<unknown> }[]`; `export const loadShiki: Load`. Built on `createHighlighterCore` from `shiki/core`, `createOnigurumaEngine(import('shiki/wasm'))`, `codeToTokens` with `themes: { light, dark }` and `tokenizeMaxLineLength`; a token whose theme rule has a background comes back without colours.
  - `web/src/main.ts`: `startHighlighter()` at idle after mount.
  - `CSP` in `shell.rs`, `crates/agent-office/tests/browser_api.rs` and `web/e2e/live.spec.ts`.

### Group 2: Code View, Colours, Copy, Show All and Markdown Fences

- **Consumes:** `highlighterState`, `highlightCode`, `Token`.
- **Produces:**
  - `web/src/code/colours.ts`: `export function colourSheet(): CSSStyleSheet` (one per app); `export function tokenClass(token: Token): string | undefined` (registers `ao-tk-<n>` on first use); `export function adoptColours(target: Document | ShadowRoot): void`.
  - `web/src/code/lines.ts`: `export const FOLD_AT = 20`; `export interface SourceLine { text: string; brk: boolean }` (`brk`: the line ends in `\n`); `export function splitLines(code: string): SourceLine[]` (joined `text + (brk ? '\n' : '')` equals `code`); `export function foldAt(count: number): number | undefined` (20 when `count > 20`).
  - `web/src/code/CodeView.vue`: props `{ code: string; language?: string; title?: string; numbers: boolean; interactive: boolean }`. DOM: a wrapper; `title` and the Copy bar marked `data-ao-ui`; `pre > code` with one `span.code-row[data-n]` per line (display block), tokens as `span.code-token.ao-tk-<n>`; rows 21 onward in one `span.code-fold` with `hidden="until-found"`; the Show All toggle marked `data-ao-ui`. With `interactive` false: no listeners, controls `disabled` and out of the tab order.
  - `web/src/code/code.css`: the code view's styles from `--ao-*` properties and `--code-light` / `--code-dark`; imported by the app and adopted (as `?inline`, a constructed sheet) by report shadow roots.
  - `web/src/text/Markdown.ts`: `case 'code'` draws `CodeView` with the info string's first word, `numbers: false`, `interactive` from a new optional `Markdown` prop `interactive` (default true; previews pass false).

### Group 3: Report Fences and Anchor Safety

- **Consumes:** `CodeView`, `whenSettled`, `adoptColours`, `code.css`.
- **Produces:**
  - `web/src/report/sanitize.ts`: `SanitizeOptions.code?: boolean`; `export function codeFence(host: Element): { language?: string; text: string } | undefined`; hosts are `div[data-ao-code]`.
  - `web/src/report/anchor.ts`: rejects `[data-ao-chart]` and `[data-ao-ui]` subtrees in counting, in `anchorOf`'s ends and in highlights.
  - `web/src/report/ReportBody.vue`: adopts `[reportSheet, codeSheet, colourSheet]`; renders a view into each code host; emits `filled` per D14.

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
    }
    export interface Patch { preamble: string; files: PatchFile[] }
    export function parsePatch(text: string): Patch | undefined
    /** A hunk's lines grouped into context rows and runs of changes (removed, then added). */
    export type HunkPart = { kind: 'context'; line: PatchLine } | { kind: 'change'; removed: PatchLine[]; added: PatchLine[] }
    export function hunkParts(hunk: Hunk): HunkPart[]
    ```
  - `web/src/code/diffColour.ts`: `export function colourHunk(h: Highlighter, hunk: Hunk, language: string): Map<PatchLine, TokenLine> | undefined` (D11).
  - `web/src/code/DiffView.vue`: props `{ patch: string; title?: string; interactive: boolean }`; falls back to `CodeView` with language `diff` when `parsePatch` returns undefined.
  - `Markdown.ts` and `ReportBody.vue`: `diff` and `patch` fences draw `DiffView`.
  - `DESIGN.md` and `theme.css`: `diff-added`, `diff-removed`.

### Group 5: Service Validation and Blocks in the UI

- **Consumes:** `CodeView`, `DiffView`.
- **Produces:**
  - `crates/ao-core/src/shapes.rs`: `content_block!(CodeBlock { language: String, source: String, title: Option<String>, })`, `content_block!(DiffBlock { patch: String, title: Option<String>, })`, both in `objects_only!`; `Block::Code(CodeBlock)`, `Block::Diff(DiffBlock)` with their match arms; `parse_block` arms `"code"` and `"diff"`; `BlockWalk` checks (D9); `pub const MAX_CODE_BYTES: usize = 256 * 1024; pub const MAX_CODE_LINES: usize = 5_000; pub const MAX_LANGUAGE_CHARS: usize = 40;` and the `title` check reusing `MAX_LABEL_CHARS`.
  - `web/src/pages/shapes.ts`: `export interface CodeBlock { type: 'code'; id?: string; showIf?: ShowIf; language: string; source: string; title?: string }`, `export interface DiffBlock { type: 'diff'; id?: string; showIf?: ShowIf; patch: string; title?: string }`, both in `ContentBlock`.
  - `web/src/blocks/items.ts`: `export function isContentBlock(block: Block): block is ContentBlock`, used by `showIf.ts`, `values.ts`, `BlocksPage.vue` and `BlockList.vue`.
  - `web/src/blocks/CodeBlock.vue` (`CodeView` with `numbers: true`) and `DiffBlock.vue`.

### Group 6: Skill and Architecture Docs

- **Consumes:** the block shapes and limits of groups 4 and 5.
- **Produces:** `SKILL.md`'s type table and Block Pages rows for `code` and `diff`, a Code and Diffs section; `examples/blocks.data.json` with one `code` and one `diff` block.

## Review Focus

- **The CSP and the engine (group 1, T3):** the string is exact in all three copies and the spec; `eval` and `new Function` still fail; nothing creates a Trusted Types policy or a Worker; only `shiki.ts` imports Shiki; no `codeToHtml` or `codeToHast`; a failed load leaves code plain and logs once.
- **Agent text into the DOM (groups 2–4):** code, patches, titles and languages only ever become text nodes; no `style` attribute anywhere; class names come from our counter, never from agent text or theme data.
- **The sanitiser (group 3, T3):** only fences are marked, by element while walking, never by attribute; a forged `data-ao-code` or `class` makes nothing; chart marking is unchanged; HTML reports unaffected.
- **Anchors (groups 3 and 4):** the anchor walker's text over a view is exactly the fence's text, in both diff layouts, folded or open; every added part is `data-ao-ui` or CSS; `filled` comes after colour or the timeout; a stale fill's wait does nothing.
- **The parser (group 4):** counts must match; no quadratic work on a 5,000-line patch; the fallback path never throws.
- **Service checks (group 5):** byte counts are UTF-8, line counts follow D9, paths name the field, nothing is partly written.
- **Accessibility (groups 2 and 4):** axe in both modes with colours applied; toggles carry `aria-expanded` or `aria-pressed`; Copy announces politely; focus marks; nothing moves focus or scrolls on its own.
- **The sink scan:** `no-html-sinks.test.ts` flags any `\bsrc\b` outside its allowed files, so new files must not write the word `src` (paths in comments included).

## Assumptions

- The owner's browser is Chromium-family, as the e2e suite is: `hidden="until-found"` and `beforematch` work there; other browsers get plain `hidden` (D8).
- The page is served from `127.0.0.1`, a secure context, so `navigator.clipboard.writeText` works after a click.
- Agents paste `git diff` output unchanged; a patch edited by hand may fail to parse and show as code.
- Code past 64 KiB or 2,000 lines is rare on a page meant for reading, and reads well enough plain.
- Shiki's `-default` themes keep their colours across 4.x patch releases; a change fails `code_theme_meets_contrast`.

## Risks / Trade-offs

- [The highlighter starts slowly: engine, two themes and 17 grammars, about 2 MB of JavaScript, compiled at startup] → It starts at idle after the first draw, code shows plain first, a report waits at most 3 seconds before painting comments, and `page_load_p95_under_200ms` must pass unchanged.
- [Colours outside the token system] → A recorded exception, named in one setting; `code_theme_meets_contrast` checks every theme colour against the code ground and tints in both modes; axe runs over coloured code and diffs; the tints and every control stay tokens.
- [`'wasm-unsafe-eval'` widens the CSP] → It lets a page compile WebAssembly from bytes a script supplies. Scripts still come only from `'self'`, JavaScript eval stays off, Trusted Types and the sanitiser are unchanged, so an attacker would first need script execution, which those already block. `wasm_compiles_and_eval_stays_blocked_under_the_csp` checks the line holds.
- [Regex slowdown on huge input, as Prism-style highlighters suffer from catastrophic backtracking; Oniguruma grammars can too] → Caps of 64 KiB, 2,000 lines and 1,000-character lines, Shiki's per-line tokenize time limit, one view per task with yields between, and `highlights_2000_lines_within_budget`. A pathological grammar and input can still stall a tab for seconds; a Worker would remove that but needs a second CSP change (D21).
- [Light diff tints are faint] → The light theme's comment colour forces them near white; the `working` and `danger` edges and the `+` and `−` marks carry the signal (D12).
- [A view that adds counted text would move anchors] → `data-ao-ui`, CSS line numbers, the exact-text tests, and Review Focus.
- [A large block makes a large DOM: 5,000 rows and tens of thousands of token spans, folded lines included] → The page's 512 KiB cap bounds it; folded content is `content-visibility: hidden` and costs no layout.
- [Split rows drift out of line when one side scrolls or wraps] → No wrapping in Split and one row height; `split_toggle_shows_old_and_new_side_by_side` checks row tops.
- [Oniguruma's BSD licence travels inside the WebAssembly, not as a package] → Group 1 checks `THIRD-PARTY-NOTICES.md` names it, and adds a `scripts/release/licence-texts/` entry if the package list misses it.
- [Another session's work collides on shared files] → Ordering and Overlap.

## Migration Plan

- No schema change and no migration: block data is stored as published, and old pages simply gain colour.
- The CSP change ships with the release; an older build serves the old CSP and draws code plain, so going back a release loses only colour.
- After merge, with the owner's yes: install the release and run the hands-on check (`tasks.md`, Workflow follow-up).

## Ordering and Overlap

Checked 12/17/2026. This branch was cut from `29db631`. `origin/main` is now `7396bb9`: `add-menu-bar-app` merged as PR 8 and is archived.

- **`add-menu-bar-app` (merged)** changed all six files the request named as shared: `DESIGN.md`, `docs/guide.md`, `docs/roadmap.md`, `plugin/skills/agent-office/SKILL.md`, `web/src/app.css` and `web/e2e/a11y.spec.ts`, among 121 files. It also changed `openspec/specs/browser-ui/spec.md`, removing the Settings requirements, none of which this change modifies. It touched none of `shell.rs`, `shapes.rs`, `web/src/report/`, `Markdown.ts`, `web/src/design/`, `main.ts` or `web/package.json`. The request expected it unpushed, with whichever branch merged second resolving the shared files by hand; it has merged, so this branch is second. Task 0.1 merges `origin/main` with one merge commit before any code, so this planning commit's roadmap row is the only thing to reconcile, and every group builds on the menu bar app.
- **`docs/roadmap.md`:** this planning commit edits only the Code and Diff Blocks row, which `main` didn't change; the merge is expected to be clean.
- **Other branches:** task 0.1 lists `git branch -r` and open PRs and records any that touch `shell.rs`, `sanitize.ts`, `anchor.ts`, `Markdown.ts`, `shapes.rs` or `tokens.test.ts`.
- **No migration**, so the schema-number hazard doesn't apply.

## Open Questions

None that change the plan. Decisions made while planning, for the owner to confirm on the plan page (each has a recommendation written in):

1. Theme ids `github-light-default` and `github-dark-default` instead of `github-light` and `github-dark` (D13).
2. Colours as classes in a constructed stylesheet instead of `style.setProperty` (D4).
3. An unparseable patch shows as code coloured by the diff grammar, not bare text (D18).
4. Fences have no line numbers; `patch` fences also draw the diff view; HTML reports stay uncoloured (D19).
5. The 1,000-character line cap (D10), the 3-second report wait and idle start (D14), the 3 px change edge (D12), "Copied" for 2 seconds (D17), the gap marker above a first hunk (D6), and the fold never splitting a run of changes (D8).
6. Code views move from `stripe` to `surface` with a `line` edge, Markdown fences included (D13).
7. One content-block list in the UI (D22) and main-thread highlighting (D21).

## Baseline

To be filled at task 0.3.

## Hands-On Check

To be filled after the merge and install.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
