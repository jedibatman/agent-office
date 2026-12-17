# Proposal: Add Code Blocks

## Why

Code has never been shown in a useful way. A code block in a report is plain monospace text, and there is no diff view, so agents describe changes in prose or link out ([roadmap](../../../../docs/roadmap.md#owner-requests-12102026), Owner Requests of 12/10/2026, item 2). Item 3 (comments on any line) comes next and needs code drawn one line per row, so comments can anchor to a file and line from the start.

**Goal:** code is coloured as VS Code colours it, everywhere it appears, with line numbers in code blocks; diffs are drawn file by file, added and removed lines marked, context folded; and nothing about the page's safety rules loosens beyond one CSP keyword.

## What Changes

- **A highlighter behind one seam** (owner decision, 12/17/2026). Shiki on its WebAssembly (Oniguruma) engine, reached only through a small interface our code owns: code and a language in, lines of tokens with light and dark colours out. Shiki lives in one adapter module; swapping it, or moving to Shiki's JavaScript engine, changes only that module.
- **CSP:** `script-src` gains `'wasm-unsafe-eval'`, which lets the page compile our own bundled WebAssembly. JavaScript `eval` stays off, inline styles stay blocked, and Trusted Types stay. Token colours reach the page through classes in a constructed stylesheet, never as markup or a `style` attribute.
- **Colour everywhere code appears:** fenced code in Markdown reports (rendered by the service, sanitised in the browser), every Markdown field the UI draws (summaries, replies, text and callout blocks, plans, drafts and the rest), and the two new blocks. Sixteen languages to start; an unknown language, or a fence with none, shows uncoloured and is never an error.
- **A `code` block** (`language`, `source`, `title?`): line numbers, Copy, and the first 20 lines with "Show all N lines" for longer code.
- **A `diff` block** (`patch`, `title?`): patch text exactly as `git diff` prints it, parsed in the browser and drawn file by file, unified by default with a per-file Split toggle, gaps between hunks as fixed "N unchanged lines" markers, Copy per file, and files after the fifth collapsed. A patch that can't be parsed shows as code. A ` ```diff ` fence draws the same view.
- **Long content folds without leaving the DOM**, so comment anchors and offsets never move, and find in page can still reach folded lines. A comment on folded lines opens them.
- **Code and diffs use the whole page column**, which `widen-page-column` (lands first) widens on large windows; the text around them keeps its width.
- **Comment anchors stay put.** In reports, the code's own text nodes keep exactly today's text; line numbers, headers, markers and controls are left out of anchor offsets and quotes.
- **Service checks:** the two blocks are content blocks with the usual `id` and `showIf`, each at most 256 KiB and 5,000 lines inside the page's 512 KiB. The service never parses a patch.
- **Design:** syntax colours come from GitHub's light and dark themes, a recorded exception to "every colour is a design token"; the diff line tints, the fold, Split and Copy controls use tokens; axe runs over code and diffs in both modes.
- **The skill** teaches agents the two blocks and ` ```diff ` fences; the guide, `DESIGN.md`, the security page, the architecture overview and the third-party notices follow. The notices gain 23 components built into Shiki's files that no package list shows: Oniguruma (BSD-2-Clause) and vscode-oniguruma (MIT), Emscripten and musl in its WebAssembly, and the 19 grammar and theme sources its language and theme files carry.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `page-store`: the `code` and `diff` content blocks, their fields and limits.
- `browser-access`: the exact CSP gains `'wasm-unsafe-eval'`.
- `browser-ui`: syntax colouring, the code and diff views, folding, Split, Copy, code in Markdown fields and reports, report sanitising and comment anchors around code, the blocks drawn on block pages.
- `visual-identity`: the code-colour exception to the token rule, the diff tint tokens and their contrast, code and diff in `DESIGN.md`.
- `claude-code-plugin`: the skill covers code and diff blocks and diff fences.

## Impact

- **Web:** new `web/src/code/` (the seam `highlight.ts`, the Shiki adapter `shiki.ts`, `colours.ts`, `lines.ts`, `patch.ts`, `diffColour.ts`, `CodeView.vue`, `DiffView.vue`, `code.css`); `web/src/main.ts` (starts loading at idle); `web/src/text/Markdown.ts`; `web/src/report/{sanitize,anchor}.ts`, `ReportBody.vue` and `ReportView.vue`; `web/src/pages/{shapes,defaults}.ts`; `web/src/blocks/{items,showIf,values}.ts`, `BlocksPage.vue`, `BlockList.vue`, new `CodeBlock.vue` and `DiffBlock.vue`; `web/src/app.css` and `web/src/report/report.css` (text-width caps skip the views; comment highlights draw in `ink`); `web/src/theme.css`; `web/package.json` and `web/pnpm-lock.yaml` (`shiki`, pinned).
- **Rust:** `crates/agent-office/src/service/shell.rs` (the CSP), `crates/ao-core/src/shapes.rs` (the two blocks). No migration, no route, no event: block data is stored as published.
- **Plugin:** `plugin/skills/agent-office/SKILL.md` and `examples/blocks.data.json`.
- **Release:** `scripts/release/notices.sh` reads a new `scripts/release/embedded/` folder of components built into a package's files; `scripts/release/test.sh` covers it.
- **Tests:** new `web/src/code/*.test.ts` and `web/e2e/code.spec.ts`; additions in `web/src/{no-html-sinks,design/tokens}.test.ts`, `web/src/report/{sanitize,anchor}.test.ts`, `web/src/text/markdown.test.ts`, `web/src/blocks/*.test.ts`, `web/e2e/{live,a11y,blocks,preview,perf,layout}.spec.ts`, `crates/ao-core/tests/pages.rs` and `fixtures/blocks.json`, `crates/agent-office/tests/{browser_api,plugin_files}.rs`.
- **Docs:** `docs/guide.md`, `DESIGN.md`, `docs/architecture/{security,README}.md`, `THIRD-PARTY-NOTICES.md`, `docs/operations.md` (notices), `docs/roadmap.md`. `docs/architecture/concepts.md` and the binding pages don't change: no role, contract or must-provide changes.
- **Security:** the CSP change and a new WebAssembly module make the branch T3 (design, Review Focus).
- **Overlap:** `add-menu-bar-app` merged to `main` after this branch was cut and touches six of the same files. `widen-page-column` merges before any code here and shares `DESIGN.md`, `app.css`, `report.css`, `theme.css`, `tokens.test.ts` and the roadmap (design, Ordering and Overlap).
