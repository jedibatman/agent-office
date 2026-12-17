# Tasks: Add Code Blocks

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Each test is named in a spec scenario or below; a test's body does what its scenario says. Playwright tests start their own service through `web/e2e/harness.ts`. See `design.md` for the decisions (D1–D24), the Global Constraints and the Interfaces per Task Group. Groups run in order; each ends with its own tests passing and updates the docs its own work describes.

"The Rust gate" means, from the repo root: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`. "The e2e steps" means: `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test` and `pnpm --dir web e2e`. "The design checks" means `pnpm --dir web design:lint` (no errors) and `sh scripts/docs/check-links.sh` (no broken link).

Branch review tier: T3 (the CSP changes and a WebAssembly engine is added; the report sanitiser, the one path for agent HTML, gains a hook; a new runtime dependency). Six reviewers and a verifier. Sensitive paths: `crates/agent-office/src/service/shell.rs`, `crates/agent-office/tests/browser_api.rs`, `web/e2e/live.spec.ts`, `web/src/code/shiki.ts`, `web/src/code/highlight.ts`, `web/src/report/sanitize.ts`, `web/src/report/anchor.ts`, `web/package.json`, `web/pnpm-lock.yaml`.

## 0. Baseline

Review tier: T0 (no behaviour).

- [ ] 0.1 Fetch. `origin/main` was `7396bb9` on 12/17/2026, past this branch's base `29db631` (`design.md` Ordering and Overlap). Merge `origin/main` with one merge commit, resolving `docs/roadmap.md` to keep `main`'s text plus this branch's Code and Diff Blocks row. Record in `design.md` under Ordering and Overlap: the merged head, and from `git branch -r` and `gh pr list`, any other branch touching `shell.rs`, `sanitize.ts`, `anchor.ts`, `Markdown.ts`, `shapes.rs` or `tokens.test.ts`. Test: `openspec validate add-code-blocks --strict` passes.
- [ ] 0.2 Run the Acceptance commands; record the run (date, commit, counts) in `design.md` under Baseline, and any failure that also fails on `origin/main` in a scratch worktree as pre-existing.
- [ ] 0.3 `docs/roadmap.md`: the Code and Diff Blocks row's status reads "In progress on `feat/add-code-blocks`", and the summary paragraph moves code and diff blocks from planned to in progress. Test: `sh scripts/docs/check-links.sh` prints no broken link. Commit "Start add-code-blocks".

## 1. Highlighter Seam, Shiki Adapter, WebAssembly and CSP

Review tier: T3 (the CSP, a WebAssembly engine, a new runtime dependency).

- [ ] 1.1 Write the failing tests.
  - New `web/src/code/highlight.test.ts`, running the real adapter under Vitest: `highlighter_tokens_join_back_to_each_line` (for a sample of each starting language, each line's tokens join to exactly that line, and the line count equals `splitLines`'s), `every_starting_language_resolves`, `file_paths_resolve_by_extension`, `unknown_or_missing_language_stays_uncoloured`, `large_code_stays_uncoloured`, `long_lines_stay_uncoloured`, each as its scenario says; and `token_with_a_theme_background_drops_its_colour` (a token matched by a theme rule that sets a background, such as `invalid.illegal`, comes back with no `light` or `dark`), `highlights_2000_lines_within_budget` (2,000 lines of TypeScript highlight in under 2,000 ms; a guard against pathological slowness, not a target), `highlighter_load_failure_leaves_code_plain` (`startHighlighter` with a `load` that rejects: the state is `failed`, `data-ao-highlighter` is `failed`, `whenSettled(10)` resolves undefined, one console error).
  - New `web/src/code/seam.test.ts`: `only_the_adapter_imports_shiki` (no file under `web/src` other than `code/shiki.ts` and tests imports `shiki` or `@shikijs/`).
  - `web/src/no-html-sinks.test.ts`: add `codeToHtml` and `codeToHast` to `SINKS`; `web_src_has_no_html_sinks` must pass.
  - New `web/e2e/code.spec.ts`: `wasm_compiles_and_eval_stays_blocked_under_the_csp`, `app_load_reports_no_csp_violation_with_the_highlighter`, each as its scenario says.
  - `web/e2e/live.spec.ts`: the `CSP` constant to D3's string (`csp_header_is_exact_on_the_shell`). `crates/agent-office/tests/browser_api.rs`: the `CSP` constant likewise (`shell_carries_csp_and_security_headers`, `errors_and_api_carry_csp`).

  Run `pnpm --dir web test`, `cargo test -p agent-office --test browser_api` and the e2e steps, and expect FAIL.
- [ ] 1.2 `web/package.json` and `web/pnpm-lock.yaml`: add `shiki` at one exact version (no range) under `dependencies` (`pnpm --dir web add shiki@<version> --save-exact`). Test: `pnpm --dir web typecheck` passes.
- [ ] 1.3 New `web/src/code/highlight.ts` (the seam, Interfaces Group 1: `Token`, `TokenLine`, `Highlighter`, `AdapterOptions`, `Load`, `HighlighterState`, `LIMITS`, `highlighterState`, `startHighlighter`, `whenSettled`, `highlightCode`) and `web/src/code/shiki.ts` (the adapter: `THEMES`, `LANGUAGES` with D10's table, `loadShiki` on `shiki/core`, `createOnigurumaEngine(import('shiki/wasm'))`, both themes, `tokenizeMaxLineLength` from `AdapterOptions`, background rules dropped). Neither file writes the word `src` (Review Focus). Test: every test in `highlight.test.ts` and `seam.test.ts` passes, and `web_src_has_no_html_sinks` passes.
- [ ] 1.4 `web/src/main.ts`: call `startHighlighter()` after mount at idle (`requestIdleCallback`, 1,000 ms timeout). Test: `app_load_reports_no_csp_violation_with_the_highlighter` fails only on the CSP (a violation for WebAssembly), and `page_load_p95_under_200ms` (`web/e2e/perf.spec.ts`) passes unchanged.
- [ ] 1.5 `crates/agent-office/src/service/shell.rs`: `CSP` gains `'wasm-unsafe-eval'` in `script-src` (D3). Test: `wasm_compiles_and_eval_stays_blocked_under_the_csp`, `app_load_reports_no_csp_violation_with_the_highlighter`, `csp_header_is_exact_on_the_shell`, `shell_carries_csp_and_security_headers`, `errors_and_api_carry_csp`, and `shell.rs`'s `headers_keep_the_asset_cache_header` and `headers_replace_any_other_cache_header` pass; `report_with_script_onerror_and_javascript_link_runs_nothing` (`web/e2e/report.spec.ts`) and `agent_html_in_fields_renders_as_text` pass unchanged.
- [ ] 1.6 `THIRD-PARTY-NOTICES.md`: run `sh scripts/release/notices.sh` and commit the result. Check that it lists `shiki` and its `@shikijs/*` packages, and carries Oniguruma's BSD-2-Clause text (it ships inside `@shikijs/engine-oniguruma`'s WebAssembly); if the text is missing, add `scripts/release/licence-texts/` coverage as the script's header describes and rerun. Test: `sh scripts/release/notices.sh --check` passes.
- [ ] 1.7 Docs. `docs/architecture/security.md`, CSP and Headers: the CSP bullet names `'wasm-unsafe-eval'` in `script-src`, that it allows compiling the bundled highlighter's WebAssembly only, and that there is still no `unsafe-inline` or `unsafe-eval`. `docs/architecture/README.md`: the Web UI paragraph names `web/src/code/`, the highlighter seam and its Shiki adapter. Test: the design checks pass.
- [ ] 1.8 Run the Rust gate and the e2e steps; commit "Load Shiki behind a highlighter seam and allow its WebAssembly".

## 2. Code View, Colours, Copy, Show All and Markdown Fences

Review tier: T2 (the Markdown drawer used by 13 components draws agent text; a stylesheet built at run time; the colour rule gains its exception).

- [ ] 2.1 Write the failing tests.
  - New `web/src/code/colours.test.ts`: `colour_classes_are_shared_through_one_sheet`.
  - New `web/src/code/lines.test.ts`: `code_rows_keep_the_source_text_exactly` (as its scenario, over `splitLines` and over a mounted `CodeView`'s rows), `fold_starts_after_line_20` (`foldAt` gives undefined for 20 lines and 20 for 21).
  - New `web/src/code/CodeView.test.ts`: `code_view_draws_plain_then_coloured` (mounted while `loading`, its rows hold the text with no `ao-tk-` class; after the state becomes `ready`, tokens carry classes and the text is unchanged), `code_view_has_no_style_attribute`, `line_numbers_are_not_text`, `show_all_reveals_folded_lines` (rows 21 onward are in one wrapper with `hidden="until-found"`; the toggle reads "Show all 45 lines", then "Show first 20 lines" with `aria-expanded="true"`), `copy_writes_the_source` (a stubbed `navigator.clipboard.writeText` receives the code; the button reads "Copied", then its label again after 2 s on fake timers), `copy_failure_says_so` (a rejecting stub: "Copy failed").
  - `web/src/text/markdown.test.ts`: `markdown_fence_draws_a_code_view` (a ` ```ts ` fence draws a `CodeView` with language `ts`, no line numbers; a fence with no language draws one with none; `renders_lists_tables_code_and_links` passes, adjusted only where it asserts the old `pre > code` shape).
  - `web/src/design/tokens.test.ts`: `code_theme_meets_contrast` (against `surface` in each mode for now; group 4 adds the tints), `design_md_covers_code_view`; `css_uses_only_theme_properties` scans `code/code.css` too (its expected list gains it).
  - `web/e2e/code.spec.ts`: `code_is_coloured_in_light_and_dark`, `long_code_folds_behind_show_all` (on a 45-line summary fence), `find_in_page_reveals_a_folded_line` (dispatches the browser's find through `page.keyboard` or, if Playwright can't drive it, calls `window.find`, and checks the `beforematch` unfold), `copy_puts_the_source_on_the_clipboard` (clipboard permissions granted to the context), `markdown_fence_draws_a_coloured_code_view`.
  - `web/e2e/a11y.spec.ts`: `a11y_code_view_light_and_dark` (a plan page with a folded and an open coloured fence, after `data-ao-highlighter` is `ready`), `code_controls_work_from_keyboard`.

  Run `pnpm --dir web test` and the e2e steps and expect FAIL.
- [ ] 2.2 New `web/src/code/colours.ts` (`colourSheet`, `tokenClass`, `adoptColours`, D4) and `web/src/code/lines.ts` (`FOLD_AT`, `SourceLine`, `splitLines`, `foldAt`). Test: `colour_classes_are_shared_through_one_sheet`, `fold_starts_after_line_20` and the `splitLines` half of `code_rows_keep_the_source_text_exactly` pass.
- [ ] 2.3 New `web/src/code/CodeView.vue` (Interfaces Group 2: rows, tokens, CSS line numbers, `data-ao-ui` parts, the fold with `hidden="until-found"` and its `beforematch` handler and plain-`hidden` fallback, Copy with its polite status, `interactive`) and `web/src/code/code.css` (from `--ao-*` properties and `--code-light` / `--code-dark` only; the code ground is `surface` with a 1 px `line` edge, D13; lines don't wrap and scroll sideways), imported in `web/src/main.ts`; `adoptColours(document)` once at start. Test: every test in `CodeView.test.ts` and `code_rows_keep_the_source_text_exactly` pass, and `css_uses_only_theme_properties` passes.
- [ ] 2.4 `web/src/text/Markdown.ts`: `case 'code'` draws `CodeView` with the info string's first word, `numbers: false`; the `Markdown` component gains an optional `interactive` prop (default true), passed down; the card and finder previews that draw Markdown pass `false`. `web/src/app.css`: the `.md pre` and `.md code` rules give way to `code.css` for fences (inline `code` spans keep theirs). Test: `markdown_fence_draws_a_code_view`, `markdown_fence_draws_a_coloured_code_view`, `code_is_coloured_in_light_and_dark`, `long_code_folds_behind_show_all`, `find_in_page_reveals_a_folded_line` and `copy_puts_the_source_on_the_clipboard` pass, and `raw_html_token_renders_as_text`, `markdown_javascript_link_is_plain_text`, `agent_html_in_fields_renders_as_text`, `reply_markdown_raw_html_renders_as_text` (`web/e2e/replies.spec.ts`), `block_text_is_never_markup` and `block_page_draws_every_block_type` (`web/e2e/blocks.spec.ts`) pass unchanged.
- [ ] 2.5 `DESIGN.md`: a Code entry under Components (rows, CSS line numbers on code blocks only, the `surface` ground and `line` edge, Copy and its Copied state, Show All, the plain first draw that only changes colour), and in Colors the recorded exception: syntax colours come from `github-light-default` and `github-dark-default` (D13), every foreground at least 4.5:1 on the code ground, checked by `code_theme_meets_contrast`. Test: `design_md_covers_code_view`, `code_theme_meets_contrast`, `theme_css_matches_design_md` and `design_tokens_meet_contrast` pass, and the design checks pass.
- [ ] 2.6 `docs/guide.md`: a short paragraph that code in any Markdown on a page is coloured by language, with Copy and Show All for long code. Test: the design checks pass.
- [ ] 2.7 Run the e2e steps, including `a11y_code_view_light_and_dark`, `code_controls_work_from_keyboard` and `a11y_no_serious_violations_light_and_dark` (unchanged); commit "Draw code with colours, Copy and Show All".

## 3. Report Fences and Anchor Safety

Review tier: T3 (the report sanitiser, the one path for agent HTML, gains a hook; comment anchors).

- [ ] 3.1 Write the failing tests.
  - `web/src/report/sanitize.test.ts`: `sanitiser_marks_markdown_code_fences_with_their_language`, as its scenario says, through `codeFence`.
  - `web/src/report/anchor.test.ts`: `anchor_offsets_skip_code_view_parts`.
  - `web/e2e/code.spec.ts`: `report_fence_is_coloured_without_csp_violation` (without the diff fence, which group 4 adds), `html_report_code_stays_uncoloured`, `comment_anchor_on_report_code_keeps_its_offsets` (the anchor's offsets and quote computed in the test from the report body's fence text as pulldown-cmark renders it, the comment submitted through the browser route as a person would, then the report opened), `comment_highlight_lands_after_code_is_coloured` (the highlighter held back by routing its chunk request until released), `selection_in_code_controls_offers_no_comment` (the Copy case), `report_preview_draws_code_still`.

  Run `pnpm --dir web test` and the e2e steps and expect FAIL.
- [ ] 3.2 `web/src/report/sanitize.ts`: `SanitizeOptions.code`; the `beforeSanitizeAttributes` hook notes code fences beside chart blocks (D19); after sanitising, each noted `pre` becomes an empty `div[data-ao-code]` host; `codeFence(host)` from a `WeakMap`, as `chartSpecText` does. Test: `sanitiser_marks_markdown_code_fences_with_their_language` passes, and `sanitiser_marks_only_markdown_chart_blocks`, `drops_style_id_name_class_attributes`, `strips_scripts_handlers_forms_frames_svg_math_style_link_meta_base` and `returns_fragment_not_string` pass unchanged.
- [ ] 3.3 `web/src/report/anchor.ts`: the walker rejects `[data-ao-ui]` subtrees as it rejects chart hosts, and `anchorOf` returns null when either end is in one; the file's header comment says so. Test: `anchor_offsets_skip_code_view_parts` passes, and `anchor_offsets_skip_chart_text`, `offsets_count_utf16_units_over_text_nodes`, `range_of_round_trips_anchor_of` and `locate_falls_back_to_nearest_quote` pass unchanged.
- [ ] 3.4 `web/src/report/ReportBody.vue`: passes `code: props.charts` (Markdown reports) to `sanitizeReport`; adopts `[reportSheet, codeSheet, colourSheet]`; renders `CodeView` (`numbers: false`, `interactive` from its prop) into each code host with `render()`, unmounting them as it does charts; when any host exists and the highlighter isn't ready, emits `filled` only after `whenSettled(3000)` and a `nextTick`, guarded by a fill counter (D14). Test: `report_fence_is_coloured_without_csp_violation`, `html_report_code_stays_uncoloured`, `comment_anchor_on_report_code_keeps_its_offsets`, `comment_highlight_lands_after_code_is_coloured`, `selection_in_code_controls_offers_no_comment` and `report_preview_draws_code_still` pass, and `comment_on_selected_report_text`, `markdown_report_renders_table_in_shadow_root`, `report_styles_do_not_leak_to_site` (`web/e2e/report.spec.ts`), `report_draws_chart_blocks`, `chart_redraws_from_state_patch_without_touching_report`, `selection_in_chart_offers_no_comment` (`web/e2e/chart.spec.ts`) and `report_preview_draws_charts_still` pass unchanged.
- [ ] 3.5 Docs. `docs/architecture/security.md`, Agent Text and Reports: code fences are recognised while DOMPurify walks the tree, like chart blocks, so agent markup can't mark a code host; the UI draws them after sanitising; colours are classes in a constructed sheet, never `style` attributes. `docs/guide.md`, Reports and Charts: code in Markdown reports is coloured, and comments on code work as on other text. Test: the design checks pass.
- [ ] 3.6 Run the e2e steps; commit "Colour report code without moving comment anchors".

## 4. Diff Parser and Diff View

Review tier: T2 (a parser of agent text into the DOM; new design tokens).

- [ ] 4.1 Write the failing tests.
  - New `web/src/code/patch.test.ts`: `parses_git_diff_file_by_file`, `hunk_counts_must_match_or_the_patch_does_not_parse`, each as its scenario says; and `gaps_between_hunks_count_unchanged_lines` (hunks at old lines 1–4 and 23–26 give `gapBefore` 0 and 18; a first hunk at old line 41 gives 40), `renames_modes_and_binary_files_parse` (a rename with similarity 100% and no hunks, a mode change, a `Binary files … differ` file, a quoted path with a space), `plain_unified_diff_parses` (`diff -u` output with no `diff --git` line), `text_before_the_first_file_is_kept` (a `git show` header becomes `preamble`), `no_newline_marker_parses` (the marker counts for neither side and is kept as `noNewline`), `file_raw_is_exactly_its_part_of_the_patch` (the files' `raw` joined after the preamble equal the input), `hunk_parts_pair_removed_and_added_runs` (`hunkParts` gives context rows and change runs in order), `a_5000_line_patch_parses_in_linear_time` (5,000 lines in under 200 ms).
  - New `web/src/code/diffColour.test.ts`: `diff_sides_are_coloured_as_whole_runs`.
  - New `web/src/code/DiffView.test.ts`: `diff_view_dom_order_is_the_patch_order` (as its scenario, also with a file folded and one collapsed), `files_after_the_fifth_start_collapsed`, `unparseable_patch_shows_as_code`, `diff_view_has_no_style_attribute`.
  - `web/src/text/markdown.test.ts`: `markdown_diff_fence_draws_the_diff_view` (unit half: a `diff` and a `patch` fence draw `DiffView`).
  - `web/src/design/tokens.test.ts`: `design_md_has_diff_tints`, `design_md_covers_diff_view`; `PAIRS` gains `ink` and `muted` on `diff-added` and `diff-removed`, so `design_tokens_meet_contrast` expects 56 pairs; `code_theme_meets_contrast` adds the two tints of each mode.
  - `web/e2e/code.spec.ts`: `diff_draws_file_by_file`, `split_toggle_shows_old_and_new_side_by_side` (also checks paired rows share a top edge), `copy_puts_the_file_patch_on_the_clipboard`, `markdown_diff_fence_draws_the_diff_view` (e2e half, on an agent reply), `diff_in_report_keeps_comment_offsets`; `report_fence_is_coloured_without_csp_violation` gains its ` ```diff ` fence; `selection_in_code_controls_offers_no_comment` gains the marker case.
  - `web/e2e/a11y.spec.ts`: `a11y_diff_view_light_and_dark`, `diff_controls_work_from_keyboard`.

  Run `pnpm --dir web test` and the e2e steps and expect FAIL.
- [ ] 4.2 New `web/src/code/patch.ts` (`parsePatch`, `hunkParts`, the types of Interfaces Group 4, D18's rules, one pass over the lines). Test: every test in `patch.test.ts` passes.
- [ ] 4.3 New `web/src/code/diffColour.ts` (`colourHunk`, D11). Test: `diff_sides_are_coloured_as_whole_runs` passes.
- [ ] 4.4 `DESIGN.md` front matter and `web/src/theme.css`: `diff-added` and `diff-removed` in both modes, chosen to pass both contrast tests (D12: the light ones near white). Test: `design_md_has_diff_tints`, `theme_css_matches_design_md`, `design_tokens_meet_contrast` and `code_theme_meets_contrast` pass.
- [ ] 4.5 New `web/src/code/DiffView.vue` (D6–D8, D15–D17: the preamble, file headers marked `data-ao-ui`, raw header lines kept as `hidden` page text, hunk header rows, context rows with their `data-ao-ui` Split copy, change runs as old and new columns, gap markers, the per-file fold, collapse toggles with files six onward collapsed, Split with `aria-pressed`, Copy of `PatchFile.raw`, `CodeView` with language `diff` when `parsePatch` fails, `interactive`); its styles in `web/src/code/code.css` (tints, 3 px `working` and `danger` edges, marks in `ink`, Split's grid, one row height, no wrapping). `web/src/text/Markdown.ts` and `web/src/report/ReportBody.vue`: `diff` and `patch` fences draw `DiffView`. Test: every test in `DiffView.test.ts`, `markdown_diff_fence_draws_the_diff_view` (both halves), `diff_draws_file_by_file`, `split_toggle_shows_old_and_new_side_by_side`, `copy_puts_the_file_patch_on_the_clipboard`, `diff_in_report_keeps_comment_offsets`, `report_fence_is_coloured_without_csp_violation` and `selection_in_code_controls_offers_no_comment` pass, and `css_uses_only_theme_properties` and `web_src_has_no_html_sinks` pass unchanged.
- [ ] 4.6 `DESIGN.md`: a Diffs entry under Components (the file header with path, counts, Split, Copy and the collapse toggle; marks, tints and edges; the unchanged-lines marker; Split's layout; folded lines; files after the fifth collapsed). `docs/guide.md`: diffs, from a `diff` fence or block, file by file, with Split and Copy, and that the lines between hunks aren't in the patch. Test: `design_md_covers_diff_view` passes and the design checks pass.
- [ ] 4.7 Run the e2e steps, including `a11y_diff_view_light_and_dark` and `diff_controls_work_from_keyboard`; commit "Draw diffs file by file with Split".

## 5. Service Validation and Blocks in the UI

Review tier: T2 (the page data shape: two new block types and their limits).

- [ ] 5.1 Write the failing tests.
  - `crates/ao-core/tests/pages.rs`: `rejects_bad_code_and_diff_blocks`, `code_and_diff_blocks_take_any_language_and_patch_text`, `rejects_code_and_diff_blocks_over_limits`, `code_block_at_its_limits_publishes`, each as its scenario says. `crates/ao-core/tests/fixtures/blocks.json` gains a `code` block and a `diff` block (one inside a group), so `publishes_block_page_with_every_block_type` covers them.
  - New `web/src/blocks/items.test.ts`: `content_blocks_are_one_list` (`isContentBlock` is true for `text`, `callout`, `table`, `code` and `diff`, false for `group` and every input; `showIf.ts`, `values.ts`, `BlocksPage.vue` and `BlockList.vue` hold no other list of content types, checked by reading their source).
  - `web/src/blocks/carry.test.ts`: `changed_code_block_clears_following_inputs` (unit half: a changed `source` clears the value after it).
  - `web/e2e/blocks.spec.ts`: `block_page_draws_code_and_diff_blocks`, `changed_code_block_clears_following_inputs` (e2e half, as its scenario); `web/e2e/preview.spec.ts`: `block_preview_draws_code_still`.

  Run `cargo test -p ao-core --test pages`, `pnpm --dir web test` and the e2e steps, and expect FAIL.
- [ ] 5.2 `crates/ao-core/src/shapes.rs`: `CodeBlock` and `DiffBlock` (`content_block!`, `objects_only!`), `Block::Code` and `Block::Diff` with every match arm, `parse_block`'s `"code"` and `"diff"`, the `BlockWalk` checks of D9 (blank, `language` length, `title` length, bytes, lines), and the constants `MAX_CODE_BYTES`, `MAX_CODE_LINES`, `MAX_LANGUAGE_CHARS`. Test: the four new `pages.rs` tests and `publishes_block_page_with_every_block_type` pass, and `rejects_bad_content_blocks`, `rejects_unknown_block_type_naming_its_path`, `rejects_blank_block_display_text`, `rejects_block_page_over_limits`, `rejects_data_over_512_kib_without_partial_write` and `block_defaults_apply_in_validation_not_storage` pass unchanged.
- [ ] 5.3 `web/src/pages/shapes.ts` (`CodeBlock`, `DiffBlock` in `ContentBlock`), `web/src/pages/defaults.ts` (no defaults for either; the switch over block types covers them), `web/src/blocks/items.ts` (`isContentBlock`, D22), `web/src/blocks/showIf.ts`, `web/src/blocks/values.ts`, `web/src/blocks/BlocksPage.vue` and `web/src/blocks/BlockList.vue` (through `isContentBlock`), new `web/src/blocks/CodeBlock.vue` (`CodeView` with `numbers: true` and the title) and `web/src/blocks/DiffBlock.vue`. Test: `content_blocks_are_one_list`, `changed_code_block_clears_following_inputs` (both halves), `block_page_draws_code_and_diff_blocks` and `block_preview_draws_code_still` pass, and `block_page_draws_every_block_type`, `each_page_type_renders_from_fixture`, `show_if_matches_shared_cases`, `carry_blocks_follows_the_rule`, `block_changes_are_marked`, `block_preview_draws_inert` and `block_inputs_are_labelled_and_described` pass unchanged.
- [ ] 5.4 `docs/guide.md`: the block page paragraph names code and diff blocks among the content. Test: the design checks pass.
- [ ] 5.5 Run the Rust gate and the e2e steps; commit "Add code and diff blocks".

## 6. Skill

Review tier: T1 (agent instructions and an example).

- [ ] 6.1 Write the failing tests in `crates/agent-office/tests/plugin_files.rs`: `skill_covers_code_and_diffs`, as its scenario says; `skill_covers_block_pages`'s block list gains `code` and `diff`. Run `cargo test -p agent-office --test plugin_files` and expect FAIL.
- [ ] 6.2 `plugin/skills/agent-office/SKILL.md`: the type table's `blocks` row and the Block Pages table gain `code` (`language`, `source`, `title`) and `diff` (`patch`, `title`), with the 256 KiB and 5,000-line limits; a Code and Diffs section after Charts in Reports: show code in a `code` block or a fence with its language, and changes as a `diff` block or a ` ```diff ` fence holding `git diff` output as is, never described in prose; the starting languages; past 64 KiB or 2,000 lines code shows uncoloured; a patch that isn't `git diff` output shows as plain code. `plugin/skills/agent-office/examples/blocks.data.json`: one `code` and one `diff` block. Test: `skill_covers_code_and_diffs`, `skill_covers_block_pages` and `plugin_skill_block_example_publishes` pass, and the other `plugin_files.rs` tests pass unchanged.
- [ ] 6.3 `docs/architecture/README.md`: recheck the Known Gaps list against what groups 1–5 built, adding any gap found (none expected). Test: the design checks pass.
- [ ] 6.4 Run the Rust gate; commit "Teach agents code and diff blocks".

## 7. Acceptance

Review tier: T0 (integration checks; no new behaviour).

- [ ] 7.1 Run every Acceptance command below and record the run (date, commit, counts) in `design.md` under Baseline.
- [ ] 7.2 Fetch; if `origin/main` moved, merge it with one merge commit, resolve, and run the Acceptance commands again; record the check under Ordering and Overlap. Test: `git merge-base --is-ancestor origin/main HEAD` succeeds.
- [ ] 7.3 Test: `openspec validate add-code-blocks --strict` passes and `sh scripts/docs/check-links.sh` prints no broken link.

## Acceptance

From the repo root, all must pass (see `docs/development.md`):

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test --workspace`
- `pnpm --dir web typecheck`
- `pnpm --dir web test`
- `pnpm --dir web build` (then `cargo build`, so the service embeds the new UI)
- `pnpm --dir web e2e`
- `pnpm --dir web design:lint` (no errors)
- `sh scripts/docs/check-links.sh` (no broken links)
- `sh scripts/release/notices.sh --check`
- `openspec validate add-code-blocks --strict`

## Workflow follow-up

- Branch review at T3 (six reviewers and a verifier), through the `personal-dev-workflow` skill, recorded in `design.md`'s Review Record; it ends "Human approval required", naming the sensitive paths above.
- Then the archive on the branch: `openspec archive add-code-blocks --yes`; the roadmap row moves to Done linking the archive folder, Owner Requests item 2 says "Done in" the change, the summary paragraph is updated; D1–D24 go in `docs/decisions/README.md`; `openspec validate --all --strict` and `sh scripts/docs/check-links.sh` are clean.
- Then the PR, through the `personal-dev-workflow` skill, with a Sensitive Areas (Review Tier T3) section.
- After the merge, with the owner's yes (it changes the machine): install the release, publish test pages, and in the owner's browser check a `code` block (colours, line numbers, Show All, Copy), a `diff` block (file by file, the unchanged-lines marker, Split, Copy, a collapsed sixth file), a fence in a summary and in a Markdown report with a comment on its code, each in light and dark. Delete the test pages afterwards and record what was seen under Hands-On Check in the archived `design.md`.
