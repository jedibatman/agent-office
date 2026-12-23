# Tasks: Add Option Mock-Ups

The owner approved the plan on 12/17/2026 and gave the go-ahead to build it on 12/22/2026.

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Each test is named in a spec scenario or below; a test's body does what its scenario says. Playwright tests start their own service through `web/e2e/harness.ts`. See `design.md` for the decisions (D1–D23), the Global Constraints and the Interfaces per Task Group. Groups run in order; each ends with its own tests passing and updates the docs its own work describes.

"The Rust gate" means, from the repo root: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`. "The e2e steps" means: `pnpm --dir web build`, `cargo build`, then `pnpm --dir web typecheck`, `pnpm --dir web test` and `pnpm --dir web e2e`. "The design checks" means `pnpm --dir web design:lint` (no errors) and `sh scripts/docs/check-links.sh` (no broken link).

Branch review tier: T3 (a socket route taking raw bytes, a browser route serving them, a schema migration with retention rules, and a check of the CSP). Six reviewers and a verifier. Sensitive paths: `crates/ao-core/src/assets.rs`, `crates/ao-core/src/migrations/0011_assets.sql`, `crates/ao-core/src/db.rs`, `crates/ao-core/src/pages.rs`, `crates/ao-core/src/shapes.rs`, `crates/agent-office/src/service/agent_api.rs`, `crates/agent-office/src/service/browser_api.rs`, `crates/agent-office/src/service/shell.rs` (only if the owner later chooses to change the CSP, D7), `web/src/api.ts`, `web/src/mockups/images.ts`, `web/src/no-html-sinks.test.ts`.

## 0. Baseline

Review tier: T0 (no behaviour).

- [x] 0.1 Fetch. Record in `design.md` under Ordering and Overlap: `origin/main`'s head, the highest file in `crates/ao-core/src/migrations/` there (expected `0010_host_ref.sql`, so this change keeps 11), and from `git branch -r` and `gh pr list` any branch touching the files that section names. If `origin/main` moved past `991f034`, merge it with one merge commit first. Test: `openspec validate add-option-mockups --strict` passes.
- [x] 0.2 Run the Acceptance commands; record the run (date, commit, counts) in `design.md` under Baseline, and any failure that also fails on `origin/main` in a scratch worktree as pre-existing.
- [x] 0.3 `docs/roadmap.md`: the "Open-ended pages 3: visual mock-ups" row's status reads "In progress on `feat/add-option-mockups`". Test: `sh scripts/docs/check-links.sh` prints no broken link. Commit "Start add-option-mockups".

## 1. Spike: Pixels Under the Real CSP

Review tier: T3 (decides whether the CSP changes).

- [x] 1.1 New `web/e2e/mockups.spec.ts` with `bitmap_from_fetched_bytes_draws_under_the_csp` and `blob_image_url_is_refused_under_the_csp`, each as its scenario says. Both run on a paired `checks` page published through the harness, listen for `securitypolicyviolation` before acting, and run their work in a task of the page's own (`setTimeout`), as `wasm_compiles_and_eval_stays_blocked_under_the_csp` does in `web/e2e/code.spec.ts`. The 4 by 4 PNG is built in the test with Node's `zlib` (a new `pngBytes(width, height, rgba)` in `web/e2e/harness.ts`) and passed in as bytes. Run `pnpm --dir web e2e -- mockups.spec.ts` after `pnpm --dir web build` and `cargo build`.
- [x] 1.2 Record the result under Spike Result in `design.md`: date, commit, Chromium version from Playwright, both outcomes. If `bitmap_from_fetched_bytes_draws_under_the_csp` passes and `blob_image_url_is_refused_under_the_csp` sees its violation, the canvas path stands and work goes on. If the canvas test fails, stop (D7): record the failure, report it to the owner with the object-URL alternative D7 describes, and start no later group; change nothing in the CSP, `crates/agent-office/src/service/shell.rs`, its test copies or `web/src/no-html-sinks.test.ts` until the owner decides. Test: both spike tests pass, and `csp_header_is_exact_on_the_shell`, `shell_carries_csp_and_security_headers` and `errors_and_api_carry_csp` pass unchanged.
- [x] 1.3 Commit "Prove image drawing under the CSP".

## 2. Asset Store and Migration 11

Review tier: T3 (a migration and a parser of untrusted bytes).

- [x] 2.1 Write the failing tests.
  - New `crates/ao-core/tests/common/mod.rs` (`#![allow(dead_code)]` and `pub mod images;`, as `crates/agent-office/tests/common/mod.rs` does), with `assets.rs`, `pages.rs` and `db.rs` each declaring `mod common;`.
  - New `crates/ao-core/tests/common/images.rs`: `png(width, height, size: Option<usize>) -> Vec<u8>` (a valid PNG with stored deflate blocks, or one fixed-Huffman run above 1 MiB of pixel data, which stored blocks couldn't fit in 2 MiB; padded by an ancillary chunk to `size` bytes), `jpeg_header(width, height, progressive: bool)`, `webp_lossy(width, height)`, `webp_lossless(width, height)`, `webp_extended(width, height)`, and the GIF, SVG, PDF and text samples.
  - `crates/ao-core/tests/db.rs`: `migration_0011_adds_asset_tables`, as its scenario says; every `assert_eq!(user_version(&conn), 10)`, all of which check the latest version (lines 129, 407, 434, 501, 599, 746, 1117, 1246, 1254, 1290, 1376, 1536, 1614 and 1710 at `991f034`), reads 11; assertions of older versions stay as they are. `without_later_tables`'s `LATER` list gains `assets` and `page_version_assets` (0 rows each), `migration_0009_adds_update_tables` leaves both out of `rest`, and `migration_10_adds_host_ref_and_keeps_rows` compares without both. `dump_as_v9` stays as it is: it drops the `host_ref` column, not tables. `open_creates_schema_v1` gains both tables' columns, the three foreign key rows of `page_version_assets` (`page_id` and `version` to `page_versions`, `sha256` to `assets`; the test's `fk` helper takes the target column) and the `page_version_assets_by_asset` index, and its comment that nothing points at `page_versions` is corrected.
  - New `crates/ao-core/tests/assets.rs`: `asset_type_comes_from_magic_bytes`, `asset_limits_are_2_mib_and_4096_px`, `same_bytes_are_stored_once` (two adds of one PNG; the page half of its scenario comes in group 4, which extends the test), each as its scenario says; `page_asset_serves_only_what_the_page_uses` and `prune_assets_keeps_used_images_and_the_last_24_hours`, which cover this group's two store calls before their callers exist.
  - Unit tests in `crates/ao-core/src/assets.rs`: `sniff_never_reads_past_the_end` (every prefix of each valid header gives an error and never panics), `jpeg_skips_markers_that_are_not_frames` (an `APP1`, a `DHT` and a `DAC` before `SOF2`), `zero_sides_are_refused`, `asset_id_is_lowercase_hex_sha256`.

  Run `cargo test -p ao-core` and expect FAIL.
- [x] 2.2 New `crates/ao-core/src/migrations/0011_assets.sql` (D15) and its `MIGRATIONS` entry in `crates/ao-core/src/db.rs`. Test: `migration_0011_adds_asset_tables`, and `migration_adds_replies_table`, `migration_0009_adds_update_tables` and every other `db.rs` test pass.
- [x] 2.3 New `crates/ao-core/src/assets.rs` (Interfaces Group 2: constants, `MediaType`, `ImageInfo`, `sniff`, `AssetId`, `Added`, `Store::add_asset` and `Store::add_asset_at`, `Store::page_asset`, `Store::prune_assets`; `drop_unused` comes in group 4 with its callers), exported from `crates/ao-core/src/lib.rs`. Test: every test in `assets.rs` (both files) passes.
- [x] 2.4 `docs/architecture/storage.md`: `assets` and `page_version_assets` in the diagram and the table list, `0011_assets.sql` in the migrations table, `SCHEMA_VERSION` 11. Test: the design checks pass.
- [x] 2.5 Run the Rust gate; commit "Store images by content (schema 11)".

## 3. Upload Route and CLI

Review tier: T3 (a socket route that takes raw bytes).

- [x] 3.1 Write the failing tests.
  - `crates/agent-office/tests/service.rs`: `asset_upload_over_socket_returns_its_id` and `asset_upload_refusals_over_socket`, each as its scenario says; the refusals test embeds its marker in a PNG `tEXt` chunk (and as plain bytes in the GIF and the oversized body) and reads the service's log file afterwards, as the startup tests there do with `read_file`.
  - `crates/agent-office/tests/browser_api.rs`: `asset_upload_route_is_socket_only`, beside `pair_codes_route_is_socket_only`. Images come from `crates/ao-core/tests/common/images.rs` through a `#[path]` module in `crates/agent-office/tests/common/`.
  - `crates/agent-office/tests/cli.rs`: `asset_add_prints_the_id`, `asset_add_refusals_exit_codes`.

  Run `cargo test -p agent-office --test service --test browser_api --test cli` and expect FAIL.
- [x] 3.2 `crates/agent-office/src/service/agent_api.rs`: `POST /assets` (`upload_asset`) with a route-level `DefaultBodyLimit::max(MAX_ASSET_BYTES)`, a 413 rejection mapped to `too_large: asset`, an empty body to `invalid_data: body`, logs of route, asset id and code only. Test: the three 3.1 route tests pass (`cargo test -p agent-office --test service --test browser_api`), and `publish_then_get_over_socket` and `error_codes_map_to_http_status` (`crates/agent-office/tests/service.rs`), `pair_codes_route_is_socket_only` (`crates/agent-office/tests/browser_api.rs`) and `error_codes_are_stable` (`crates/ao-core/tests/db.rs`) pass unchanged.
- [x] 3.3 `crates/agent-office/src/cli/client.rs` (`post_bytes`), new `crates/agent-office/src/cli/asset.rs`, and `Command::Asset` in `crates/agent-office/src/cli/mod.rs`. Test: `asset_add_prints_the_id` and `asset_add_refusals_exit_codes` pass, and `deep_input_is_too_large` and `invalid_type_exits_2_with_choices` pass unchanged.
- [x] 3.4 Docs. `docs/architecture/concepts.md`, Agent to Office Service: an Images bullet (add an image's bytes, get its id, name the id in page data; refused past the limits); Glossary: Image. `docs/architecture/README.md`: `assets.rs` and `cli/asset.rs` in the Component Map, `asset` in the command list. `docs/architecture/security.md`, Socket Auth or a new Images section: the upload route's checks (type by signature, sides from the header, sizes, logs). Test: the design checks pass.
- [x] 3.5 Run the Rust gate; commit "Add images over the socket and the CLI".

## 4. Shapes, Publish Checks and Retention

Review tier: T3 (the page data shape, and retention and budgets inside the publish and delete transactions).

- [x] 4.1 Write the failing tests.
  - `crates/ao-core/tests/pages.rs`: `publishes_images_on_options_asks_and_block_inputs`, `rejects_bad_image_frames`, `rejects_bad_image_blocks`, `rejects_publish_naming_an_unknown_image`, `delete_removes_page_images_in_the_same_transaction` (running `PRAGMA foreign_key_check` after each step), each as its scenario says.
  - `crates/ao-core/tests/assets.rs`: `same_bytes_are_stored_once` gains its two pages; `image_is_kept_while_a_kept_version_uses_it`, `image_used_by_another_page_survives_a_prune`, `prune_removes_unused_uploads_after_24_hours` (adds with `add_asset_at` at set times, then calls `prune_assets` at 23 hours 59 minutes and at 24 hours 1 minute after X's add, as the answers prune tests in `crates/ao-core/tests/answers.rs` pass their clock), `page_image_budget_counts_distinct_images_in_kept_versions`. Every test ends with `PRAGMA foreign_key_check` empty. `delete_removes_page_images_in_the_same_transaction` also re-adds X just before the delete and checks X still goes. `add_asset_at` is used only where the 24-hour prune test sets the clock; every other test adds with `add_asset`.
  - `crates/agent-office/tests/cli.rs`: `asset_add_then_publish_options_with_mockups`.

  Run `cargo test -p ao-core` and `cargo test -p agent-office --test cli` and expect FAIL.
- [x] 4.2 `crates/ao-core/src/shapes.rs` (Interfaces Group 4: `ImageRef`, `images` on `QuestionOption` and `Ask`, `ImageBlock`, `Block::Image` and every match arm, `parse_block`'s `"image"`, `check_images` from `check_questions`, `check_options`, the asks loop and `BlockWalk`, `PageData::asset_refs`). Test: `publishes_images_on_options_asks_and_block_inputs` (shape half), `rejects_bad_image_frames` and `rejects_bad_image_blocks` pass, and `publishes_every_adapted_it_pages_example`, `publishes_block_page_with_every_block_type`, `rejects_bad_content_blocks`, `rejects_unknown_block_type_naming_its_path`, `defaults_are_applied_in_validation_not_stored` and `block_defaults_apply_in_validation_not_storage` pass unchanged.
- [x] 4.3 `crates/ao-core/src/assets.rs`: `drop_unused` (Interfaces Group 4), called from `crates/ao-core/src/pages.rs` `publish` (D11: the unknown-asset check is the first statement after `let tx = self.write_tx()?`, before the `existing` page query, so a refusal has written nothing; then the use rows, the pruned versions' use rows, `drop_unused` over the images the pruned versions used, and the budget) and `delete_page` (D14: gather the images its versions use, delete its use rows before `page_versions`, then `drop_unused`). Test: every test of 4.1 passes, and `delete_removes_page_versions_state_and_answers`, `refused_delete_changes_nothing`, `delete_removes_replies`, `rejects_data_over_512_kib_without_partial_write` and the version-pruning tests in `pages.rs` pass unchanged.
- [x] 4.4 `crates/agent-office/src/service/mod.rs`: `prune_assets` as the prune's fourth part, run even if another part fails, logging `pruned_assets` when above 0. Tests in `crates/agent-office/tests/service.rs`: `sweep_and_prune_log_their_counts` also seeds an unused image whose `uploaded_ms` is set to 1 while the service is stopped, waits for `pruned_assets=1`, and checks the line holds no asset id; new `prune_assets_runs_when_another_part_fails` stops the service, adds a trigger `BEFORE DELETE ON answers` that raises an error and an old Taken answer so the answers part fails, seeds the same old unused image, starts it, and waits for `pruned_assets=1` and the logged prune failure. Both pass, and `prune_removes_unused_uploads_after_24_hours` passes.
- [x] 4.5 Docs. `docs/architecture/storage.md`, Retention: rows for `assets` and `page_version_assets` (kept while a kept version uses them; removed in the publish or delete that ends the last use; unused uploads after 24 hours), the per-page limit, no cap on unused uploads, and "each of its four parts". `docs/architecture/runtime.md`: the Prune row names unused images. `docs/architecture/flows.md`, Publish: the image checks and the budget. `docs/operations.md`, Back Up: images are stored in the database file, so its backup holds them. Test: the design checks pass.
- [x] 4.6 Run the Rust gate; commit "Check image references, budgets and retention".

## 5. Serve Route

Review tier: T3 (a browser route that serves stored bytes).

- [x] 5.1 Write the failing tests in `crates/agent-office/tests/browser_api.rs`: `page_image_route_serves_images_the_page_uses`, `page_image_route_needs_cookie_and_header`, `page_image_route_stops_when_the_version_is_pruned`. Run `cargo test -p agent-office --test browser_api` and expect FAIL.
- [x] 5.2 `crates/agent-office/src/service/browser_api.rs`: `GET /pages/{id}/assets/{asset}` (`get_asset`), with the D16 headers and logs of route, page id, asset id and code. Test: the three tests pass, and `unknown_api_route_is_404_after_auth`, `errors_and_api_carry_csp`, `shell_carries_csp_and_security_headers` and `api_body_over_64_kib_is_413` pass unchanged.
- [x] 5.3 Docs. `docs/architecture/security.md`: the serve route's scope (kept versions of that page only, 404 alike) and headers. `docs/architecture/concepts.md`, Owner UI to Office Service: reading a page's images. Test: the design checks pass.
- [x] 5.4 Run the Rust gate; commit "Serve a page's images to the paired browser".

## 6. Images in the UI

Review tier: T3 (agent data drawn in new components, and it edits `web/src/api.ts`, `web/src/mockups/images.ts` and `web/src/no-html-sinks.test.ts`, all sensitive paths).

- [x] 6.1 Write the failing tests.
  - `web/src/pages/defaults.test.ts`: `defaults_keep_images_on_options_and_asks` (an option's and an ask's `images` come through `optionsData` and `decisionsData` unchanged; absent stays absent).
  - New `web/src/mockups/images.test.ts`: `asset_blob_fetches_once_per_pair` (a stubbed `fetch` sees one request, with `X-Agent-Office: 1`, for three calls on one pair, and a second after `forgetPage`), `decode_fits_the_box_and_never_upscales` (a stubbed `createImageBitmap` returning bitmaps of 4,000 by 1,000 and 200 by 100 for the full decode, in a 400 by 300 box at pixel ratio 2: the first is resized once to 800 by 200 and its full bitmap closed; the second is not resized and is returned as is), `decodes_run_one_at_a_time` (as its scenario says).
  - New `web/src/mockups/MockupViewer.test.ts`: `viewer_steps_only_items_with_images`, `viewer_number_keys_switch_frames`, `viewer_keeps_its_item_on_a_new_version` (the item id kept; the "removed" notice with only Close when its images go).
  - `web/src/no-html-sinks.test.ts`: `createObjectURL` added to `SINKS` with its sample; `web_src_has_no_html_sinks` must pass.
  - `web/e2e/mockups.spec.ts`: `thumbnail_click_opens_the_view_without_picking`, `changed_mockup_marks_its_option_changed`, `full_size_view_fits_the_window`, `full_size_view_steps_options_and_switches_frames`, `full_size_view_follows_a_new_version`, `pick_this_selects_the_option_from_the_view`, `each_image_is_fetched_once_per_page_view` (counted with `page.on('request')`), `missing_or_failing_image_says_so` (the 404 and the one-time 500 from `page.route`), `mockup_interface_text_is_marked` (options half: the blocks page with a captioned image block comes in 7.1), each as its scenario says. `web/e2e/harness.ts` gains `addAsset(svc: Service, bytes: Buffer): Promise<string>`: it writes the bytes to a temp file under `svc.tmp` and runs `cli(svc, 'asset', 'add', file)` (`cli` spawns with stdin ignored), returning the `asset` of the JSON line.
  - `web/e2e/preview.spec.ts`: `previews_never_load_mockups`, options-page half (the blocks half comes in 7.1).
  - `web/e2e/a11y.spec.ts`: `mockup_view_works_from_keyboard`.
  - `web/src/design/tokens.test.ts`: `design_md_covers_mockups`; `css_uses_only_theme_properties` scans `mockups/mockups.css` too.
  - `web/src/icons/Icon.test.ts`: `every_mapped_icon_exists` gains the key `mockup`.

  Run `pnpm --dir web test` and the e2e steps and expect FAIL.
- [x] 6.2 `web/src/pages/shapes.ts` (`ImageRef`, `images?` on `QuestionOption` and `Ask`) and `web/src/pages/defaults.ts` (`option()` and `ask()` copy `images`). Test: `defaults_keep_images_on_options_and_asks` and `each_page_type_renders_from_fixture` pass.
- [x] 6.3 `web/src/api.ts` (`fetchAsset`), new `web/src/mockups/scope.ts`, `web/src/mockups/images.ts`, `web/src/mockups/MockupCanvas.vue` and `web/src/mockups/mockups.css` (imported in `web/src/main.ts`; canvas size through classes and the CSSOM, never a `style` attribute). None of them writes the word `src`, in code or comments. `web/src/views/PageView.vue`: `provideAssetPage`. Test: `asset_blob_fetches_once_per_pair`, `decode_fits_the_box_and_never_upscales`, `decodes_run_one_at_a_time` and `web_src_has_no_html_sinks` pass.
- [x] 6.4 New `web/src/mockups/MockupThumb.vue` (D19, D20) and `web/src/mockups/MockupViewer.vue` (D18); `web/src/pages/OptionCard.vue` draws the thumbnail and emits `enlarge`; `web/src/pages/QuestionCard.vue`, `web/src/blocks/ChoiceInput.vue` and `web/src/blocks/MultiInput.vue` each register their options with `useOptionMockups` (`web/src/mockups/options.ts`), wired to their pick handlers, for the page's one viewer (`web/src/mockups/MockupHost.vue`, drawn by `web/src/views/PageView.vue`); `web/src/icons/map.ts` adds Lucide's `Image` as `mockup`, for the preview icon. Test: the three `MockupViewer.test.ts` tests and every 6.1 e2e test pass, and `block_page_draws_every_block_type`, `block_preview_draws_inert`, `agent_html_in_fields_renders_as_text`, `a11y_no_serious_violations_light_and_dark`, `delete_confirm_is_modal_with_backdrop` and `page_load_p95_under_200ms` pass unchanged.
- [x] 6.5 `DESIGN.md`: a Mock-Ups entry under Components (thumbnail box and frame count, the enlarge affordance, the full-size view's parts, Pick This and its pressed state, the missing and failed states, the preview icon), and the `mockup` icon under Icons. `docs/guide.md`, Page Types: mock-ups on options, the full-size view, its keys and Pick This. `docs/architecture/security.md`, Agent Text and Reports: images are drawn from fetched bytes on a canvas, never from a URL, and `alt`, labels and captions are text. Test: `design_md_covers_mockups` and `css_uses_only_theme_properties` pass, and the design checks pass.
- [x] 6.6 Run the e2e steps; commit "Show mock-ups on options with a full-size view".

## 7. Asks and the Image Block

Review tier: T2 (a new block type and the decisions page drawn with images).

- [x] 7.1 Write the failing tests.
  - `web/e2e/mockups.spec.ts`: `thumbnails_draw_on_options_asks_and_block_inputs`, `image_block_draws_with_caption_and_frames`, `pick_this_hidden_when_not_answerable`, `mockup_pages_report_no_csp_violation`, each as its scenario says. `pick_this_hidden_when_not_answerable` already exists with its block inputs part, written in group 6's review, and `closed_page_still_opens_the_view` covers a closed options page: add the page read-only while the agent works, the ask and the image block.
  - `web/e2e/a11y.spec.ts`: `a11y_mockups_light_and_dark`.
  - `web/src/blocks/items.test.ts`: `content_blocks_are_one_list` expects `image` among the content types.
  - `web/e2e/preview.spec.ts`: `previews_never_load_mockups` gains its blocks page with an image block.
  - `web/e2e/mockups.spec.ts`: `mockup_interface_text_is_marked` gains its blocks page with a captioned image block (the caption half).

  Run `pnpm --dir web test` and the e2e steps and expect FAIL.
- [x] 7.2 `web/src/pages/Decisions.vue`: a thumbnail per ask with images, and its asks registered with `useMockupList` for the page's viewer, with no Pick This. Test: `thumbnails_draw_on_options_asks_and_block_inputs` passes for the decisions page, and the decisions cases of `each_page_type_renders_from_fixture` pass unchanged.
- [x] 7.3 `web/src/pages/shapes.ts` (`ImageBlock` in `ContentBlock`), `web/src/pages/defaults.ts` (`block()` case `'image'`), `web/src/blocks/items.ts` (`CONTENT_TYPES` gains `image`), new `web/src/blocks/ImageBlock.vue` (named by `caption`, else the first frame's `alt`), `web/src/blocks/BlockList.vue`. Test: every 7.1 test passes, `previews_never_load_mockups` and `mockup_interface_text_is_marked` included, and `content_blocks_are_one_list`, `block_page_draws_every_block_type`, `block_preview_draws_inert`, `show_if_matches_shared_cases` and `carry_blocks_follows_the_rule` pass.
- [x] 7.4 `docs/guide.md`: images on decisions-page asks, and the image block in the block page paragraph. `DESIGN.md` Mock-Ups: the image block. Test: `design_md_covers_mockups` passes and the design checks pass.
- [x] 7.5 Run the e2e steps; commit "Show mock-ups on asks and in image blocks".

## 8. Skill and Docs

Review tier: T1 (agent instructions and docs).

- [ ] 8.1 Write the failing tests in `crates/agent-office/tests/plugin_files.rs`: `skill_covers_mockups` and `skill_gives_mockup_limits`, as their scenarios say; `skill_covers_block_pages`'s block list gains `image`. Run `cargo test -p agent-office --test plugin_files` and expect FAIL.
- [ ] 8.2 `plugin/skills/agent-office/SKILL.md`: the Mock-Ups section (D21) after Code and Diffs, with the two-command flow (`agent-office asset add`, then `images` on the option), an options example with one frame and one with Before and After frames, the never-paste rule, the limits, the 24-hour rule and the re-add rule (a publish refused for an unknown `asset` after a page delete: add the file again and publish again); the type table's options and decisions rows name `images`; the Block Pages table gains `image` (`images`, `caption`). Test: `skill_covers_mockups`, `skill_gives_mockup_limits`, `skill_covers_block_pages` and `plugin_skill_block_example_publishes` pass, and the other `plugin_files.rs` tests pass unchanged.
- [ ] 8.3 `docs/architecture/README.md`: the Component Map's Web UI paragraph names `web/src/mockups/`; recheck Known Gaps against what groups 1–7 built and add any gap found. Recheck `docs/architecture/bindings/` (no change expected, D22). Test: the design checks pass.
- [ ] 8.4 Run the Rust gate; commit "Teach agents to attach mock-ups".

## 9. Acceptance

Review tier: T0 (integration checks; no new behaviour).

- [ ] 9.1 Run every Acceptance command below and record the run (date, commit, counts) in `design.md` under Baseline.
- [ ] 9.2 Fetch; if `origin/main` moved, merge it with one merge commit, resolve, and run the Acceptance commands again. Recheck that no migration numbered 11 landed on `main` (renumber this one if it did, AGENTS.md); record the check under Ordering and Overlap. Test: `git merge-base --is-ancestor origin/main HEAD` succeeds.
- [ ] 9.3 Test: `openspec validate add-option-mockups --strict` passes and `sh scripts/docs/check-links.sh` prints no broken link.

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
- `sh scripts/release/notices.sh --check` (unchanged: no dependency added)
- `sh scripts/release/test.sh`
- `openspec validate add-option-mockups --strict`

## Workflow Follow-Up

- Branch review at T3 (six reviewers and a verifier), through the `personal-dev-workflow` skill, recorded in `design.md`'s Review Record; it ends "Human approval required", naming the sensitive paths above.
- Then the archive on the branch: `openspec archive add-option-mockups --yes`; the roadmap row "Open-ended pages 3: visual mock-ups" moves to Done linking the archive folder, the summary paragraph is updated, and "Open-ended pages 5: agent HTML in a locked frame" stays planned; D1–D23 go in `docs/decisions/README.md`; `openspec validate --all --strict` and `sh scripts/docs/check-links.sh` are clean.
- Then the PR, through the `personal-dev-workflow` skill, with a Sensitive Areas (Review Tier T3) section.

## Hands-On Check (Owner, After Merge)

Not tracked: it runs after the archive and merge, with the owner's yes (it changes the machine). Record what was seen under Hands-On Check in the archived `design.md`.

- Install the release (or let the updater in auto mode do it) and confirm `agent-office service check` reports schema 11.
- An agent adds a PNG, a JPEG and a WebP with `agent-office asset add`, and publishes an options page of three options (one with Before and After frames, one with none), a decisions page with an image on one ask, and a blocks page with an image block and a `choice` input with images.
- In the owner's browser, in light and dark: thumbnails sit under each option's name and the cards stay stacked; clicking a thumbnail enlarges without picking; Left and Right step only through options with images; 1 and 2 switch frames; Pick This picks and shows as pressed, and is absent on the ask and the image block; Escape returns focus to the last thumbnail; the page list's card and the finder show the image icon, not the image.
- Delete the test pages, then confirm with a read-only `sqlite3 "file:<home>/agent-office.sqlite?mode=ro" "SELECT count(*) FROM assets"` that their images are gone (0 unless other pages use images).
