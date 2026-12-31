# Tasks: Add a Cover Frame

Start from `main` with the page-type change merged. Test first: each test fails before its code exists.

## 1. The Store (Review Tier T2)

- [ ] 1.1 `crates/ao-core/tests/pages.rs`: `rejects_bad_image_frames` gains `cover` as `"yes"`, `1` and `null` (`images[0].cover`); `publishes_a_cover_on_options_and_asks` and `rejects_a_second_cover` are new; `rejects_bad_image_blocks` gains a second frame with a cover, and accepts `cover: false`.
- [ ] 1.2 `crates/ao-core/src/shapes.rs`: `ImageRef.cover`, the rule in `check_images`, and the refusal in the `Block::Image` arm (D1, D4). 1.1 passes.

## 2. The UI (Review Tier T2)

- [ ] 2.1 `web/src/pages/shapes.ts` and `web/src/pages/defaults.ts`, with `defaults_keep_the_cover_on_options_and_asks` in `web/src/pages/defaults.test.ts`: `true` is kept, `false` and anything else read as undefined, and an item without one reads as before.
- [ ] 2.2 `web/src/mockups/MockupThumb.vue` and `web/src/mockups/mockups.css` (D1, D3), with `thumbnail_shows_and_names_its_cover` in `web/src/mockups/MockupThumb.test.ts`: the cover's asset is drawn, the corner reads "After, 2 of 2" and is `aria-hidden`, and the description is its `alt` then those words from one hidden span; with no cover, the first frame and "2 frames"; with a cover on an only frame, no corner.
- [ ] 2.3 `web/src/answer/staged.ts` and `web/src/answer/carry.ts` (D5), with these in `web/src/answer/carry.test.ts`: `frame_order_and_cover_are_no_change` for an option, an ask, a plan question with its verdict, a block `choice` and an `image` block with an input after it; and `work_saved_before_frame_order_was_ignored_still_carries`, whose stored hashes are written out as today's code makes them, for every case the spec names. In `web/src/answer/submitted.test.ts`: `prefill_keeps_a_pick_across_a_new_frame_order`. In `web/src/views/PageView.vue`, `start()` refreshes the hashes of stored work on the version shown that has this page's `created`; its test is in 2.4.
- [ ] 2.4 `web/e2e/mockups.spec.ts`: `card_shows_its_cover_and_the_view_opens_on_the_first_frame` (an option and an ask), `thumbnail_is_described_by_its_cover`, `new_frame_order_or_cover_keeps_your_pick`, `work_saved_before_frame_order_was_ignored_survives_a_later_order` (storage seeded with an old-form record that has the page's `created`; after the new order the pick is on screen and in storage), `long_cover_label_is_cut_short_in_the_thumbnail` at 320 px. The existing tests there pass unchanged. `mockup_interface_text_is_marked` gains a card with a cover.

## 3. The Skill and Docs (Review Tier T1)

- [ ] 3.1 `crates/agent-office/tests/plugin_files.rs`: `skill_covers_the_cover_frame` is new, as the spec says; `skill_covers_mockups` expects the example's frames as Before, After.
- [ ] 3.2 `plugin/skills/agent-office/SKILL.md`: the Mock-Ups example, the Frames and Next Rounds bullets, and the `image` row (D4 to D6). 3.1 and `skill_gives_mockup_limits` pass.
- [ ] 3.3 `DESIGN.md` (Mock-Ups: Thumbnail, Frame count, Full-size view; the words "frame count" stay, since `design_md_covers_mockups` needs them), `docs/guide.md` (the mock-up paragraph and its list), `docs/roadmap.md`, and the release notes as Assumptions says. `docs/decisions/README.md` follows at the archive.

## 4. Acceptance

- [ ] 4.1 Run and record in `design.md`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `pnpm --dir web typecheck`, `pnpm --dir web build` then `cargo build`, `pnpm --dir web test`, `cargo test`, `pnpm --dir web e2e`, `pnpm --dir web design:lint`, `sh scripts/docs/check-links.sh`, `openspec validate add-cover-frame --strict`.
- [ ] 4.2 With the built binary on a scratch home: publish the skill's own example with two real pictures, and see the card, the view and a round that only swaps the order. Before and after screenshots go on the pull request's approval page.
- [ ] 4.3 An independent review of the branch ends with no material findings.
