# Design: Add a Cover Frame

## Context

See the proposal for why. How it works on `feat/change-page-type` at `d2331d02`, which this is built on:

- **The card:** `web/src/mockups/MockupThumb.vue` draws `images[frame]`, with `frame` 0 unless an `image` block passes the one its buttons chose. Its corner says "2 frames", and the button is described by the drawn frame's `alt`, then those words.
- **The full-size view:** `web/src/mockups/MockupViewer.vue` sets `wanted` to 0 on opening and on each step, so every item opens on its first frame. For an `image` block that is so whichever frame the page shows (`add-option-mockups` D18, As built).
- **Unsent picks:** `fingerprints` in `web/src/answer/staged.ts` hashes each item whole, frames in their listed order. `carryOver` in `web/src/answer/carry.ts` marks an item changed when its hash differs from the stored one, and clears what was picked on it. So a new order clears a pick today, and so would a marker.
- **The checks:** `check_images` in `crates/ao-core/src/shapes.rs` checks every `images` list, for options, asks and image blocks alike. Unknown fields are refused. Data is stored and sent to the browser as published.

## Goals and Non-Goals

**Goals:** frames can be listed in the order they happened while the card shows the most useful one; a page that marks none looks as it does now; a change of only the order or the mark costs the owner nothing they had picked.

**Non-Goals:**

- No new way to compare frames, such as side by side or a slider.
- The full-size view keeps showing a frame by its place, not its label. If the agent publishes a new order while the view is open, the frame under the reader can become another one, as it can today. An `image` block already follows the label; giving the view the same is a follow-up if it ever bites.
- The mark isn't added to pages already published.

## Global Constraints

- The field is `cover`, a boolean, `false` when left out. JSON `null`, a string or a number is refused.
- At most one `cover: true` in a list; none in an `image` block.
- Words in the card's corner: `<label>, <place> of <count>` with a cover, as in "After, 2 of 2"; `<count> frames` without, as today.
- 1 to 4 frames, labels required and different with two or more: unchanged.
- No absolute local paths, no signing, no attribution lines. The clean-room rule in `AGENTS.md`.

## Decisions

The owner decided D1 to D5 on the plan page (12/31/2026); see Owner's Answers.

### D1. The Mark Is `"cover": true` on a Frame (Owner, 12/31/2026)

As an album's cover is one of its pictures, out of order and still in its place. It sits on the frame it is about, so it moves with the frame when the list is reordered, and all three places that take `images` read one shape.

Passed over: a field beside `images` naming the shown frame, such as `"cover": "After"`. Two marks would then be impossible rather than refused. But the name can point at no frame, so there is still one mistake to refuse; it goes stale when a label is reworded; and it needs adding to every shape that holds `images`. What would change this: frames gaining a second mark, which would favour naming them from outside.

A second cover is refused at its own path. A cover on an only frame is accepted and does nothing, since the card shows that frame anyway. `false` is accepted and means nothing, as `recommended: false` does.

### D2. The Full-Size View Opens on the First Frame (Owner, 12/31/2026)

Always, whichever frame the card shows, on opening and on stepping. So the reader sees Before, then After, which is what the owner asked for. The cost: the picture you press isn't the first you see. D3 makes up for it, the frame buttons show where you are, and pressing 2 or After gets there.

Passed over: opening on the frame you pressed. It is what a picture button does elsewhere, but the reader then starts at the end and has to go back, which is most of what bothered the owner.

### D3. The Card Names a Marked Cover (Owner, 12/31/2026)

"After, 2 of 2" in the corner, in place of "2 frames". It says which picture this is and that another comes before it, so D2 is no surprise. Only on a card with a mark, so other cards don't change. A long label (up to 40 characters) is cut short with an ellipsis; the place never is. The words stay part of the button's description, not its name (`add-option-mockups` D19), and carry `data-ao-ui`. Cutting only the label short takes two boxes, which browsers read out as "After , 2 of 2". So the button is described by one hidden copy of the whole words, and the visible ones are hidden from screen readers. A card with no cover keeps today's markup.

### D4. An `image` Block Takes No Cover (Owner, 12/31/2026)

Its frame buttons are on the page, so listed in order it shows Before with After one press away: the reading order wanted. A mark would start it at the end. It is refused rather than ignored, so an agent that sets one learns it does nothing. Allowing it later breaks no page; taking it back would.

### D5. Order and Cover Are No Change (Owner, 12/31/2026)

The hash of an item leaves out `cover` and takes the frames of each `images` list sorted by label, compared by code unit. The labels of two or more frames differ, so the order is always settled. The pictures, their `alt` and their `label` still count: another picture or another word clears the pick, as today.

This holds on pages that mark none too: a new order alone no longer clears a pick there. It is the one way such a page behaves differently.

**Work saved before this.** A browser can hold picks whose stored hash has the frames as listed and no cover, since today's UI drops a field it doesn't know. Under the new hash, Now and Later would come out as Later and Now, and the update itself would clear the pick. Two steps prevent it:

- **On the same version,** `PageView.vue`'s `start()` uses stored work as it is, without `carryOver`. There it now replaces the stored hashes with fresh ones. A version's data never changes, so they describe what was picked on. Only work stored with this page's own creation time is refreshed: a record without one, from builds before mock-ups existed, could come from a deleted page with the same id.
- **On a newer version,** `carryOver` also accepts the old form of the hash: frames as listed, `cover` left out. An item is unchanged when either matches.

Two cases are left. A tab still on the old UI can clear a pick the new one stored (see Risks). The other is work saved by the old UI, first opened after the agent has also changed the order. After and Before still carry, because that is already the sorted order; other labels may clear, once. Neither hash can match an item whose frames differ, since both cover every picture, `alt` and `label`.

### D6. The Skill Says It Once

The Frames bullet: list frames in the order they happened, and mark the one the card should show. The section's example lists Before, then After with the mark. The `image` row and the Next Rounds bullet say what they need to (D4, D5).

As built, order and cover have their own bullet right after Frames, which was already long.

## Interfaces

### Group 1: The Store

- `ImageRef` in `crates/ao-core/src/shapes.rs` gains `#[serde(default)] pub cover: bool`.
- `check_images(at, images)`: a second `cover` fails at `{at}.images[{i}].cover`. The `Block::Image` arm then refuses any cover at `{at}.images[{i}].cover`, so a block with two covers names the second, and one with one names that.

### Group 2: The UI

Consumes `cover` in page data as published.

- `web/src/pages/shapes.ts`: `ImageRef.cover?: true`.
- `web/src/pages/defaults.ts`: `images()` sets `cover` to `true` or leaves it undefined, never `false`, so an item without one reads as it did.
- `web/src/mockups/MockupThumb.vue`: `frame` has no default; the frame drawn is `images[frame ?? <the cover's place, else 0>]`. With a cover the corner is `aria-hidden` and holds two spans, the label (cut short) and the rest; an `sr-only` span with `data-ao-ui` holds the whole words for `aria-describedby`.
- `web/src/answer/staged.ts`: `fingerprints(data, title?)` hashes items as D5 says; `fingerprintsAsListed(data, title?)` differs only in keeping the listed order. Both leave out `cover`. The change to an item is its own function over `images` and `options[].images`, not a rule in `sortedJson`, which also reads values keyed by an agent's ids.
- `web/src/answer/carry.ts`: `carryOver` compares with both, and stores the new form.
- `web/src/views/PageView.vue`: `start()` sets `prints: fingerprints(d, p.title)` on stored work of the version and type shown whose own stored `created` equals the page's, checked before `start()` fills it in. The watcher on `staged` then saves it. Storage has to get the new hashes too: `storedElsewhere` compares the stored record with the tab's whole, hashes included, and would take this tab's own work for another tab's.
- `MockupViewer.vue`, `MockupHost.vue`, `scope.ts`, `options.ts` and `ImageBlock.vue` don't change.

### Group 3: The Skill and Docs

Consumes the field name and refusals of group 1, and the words of group 2.

## Rule Mistakes Out

1. **Mistakes made impossible, and what catches the rest.** One shape for every place, so the mark can't work on options and be forgotten on asks. The store refuses two covers and one where it does nothing. An agent that marks none gets today's card. Nothing can catch an agent that still lists After first with no mark: that page is valid and looks as pages do today. The skill's example and a test on its text are what there is.
2. **Is the code it copies worth copying?** The check follows `check_images`' own loop, and the optional flag follows `recommended`. Both are sound.
3. **Does anything take judgment to use safely?** Which picture is the most useful one, which the skill already asks agents to judge. The two steps in D5 for older work are easy to delete as dead code, so a test holds each.

## Review Focus

Whether anything can lose or wrongly keep a pick: the two hashes, frames that share a picture, an `image` block's inputs after it, a plan verdict, and the pre-fill from the last answer. Pages with no mark drawing exactly as now. The corner's words at 320 px and in the button's description.

## Risks

- **An open tab from before the update** ignores the mark and shows the first frame, which on a new page is Before. It says it is out of date and offers Reload.
- **Work saved by the old UI and first opened after a new order** may lose its pick once (D5).
- **Work saved by the new UI and opened by an older one** (a tab not yet reloaded, or after a rollback) loses a pick at the page's next version if the item has several frames that aren't listed in label order, as Before, After isn't. The older build can't be changed. An old tab that already shows the page keeps its own hashes and is safe.
- **An older Agent Office** can't read a page with a mark, as with any new field. Nothing installs an older version by itself except the guard that puts the last one back when a new one can't start, and then no such page exists yet.

## Ordering and Overlap

- **[Let a Page Change Its Type](https://github.com/jedibatman/agent-office/pull/55), open on 12/31/2026:** ordering dependency. It changes `carry.ts`, `staged.ts`, `PageView.vue`, `MockupViewer.vue`, `SKILL.md`, `DESIGN.md` and `docs/guide.md`, and none of the requirements changed here. Implementation starts from `main` once it is merged.
- **`ask-on-pages`, not merged at planning time:** conflict risk in `SKILL.md`, `DESIGN.md`, `docs/guide.md`, `docs/roadmap.md` and the release notes, in other sections.
- **Codex answers and waking:** shares `SKILL.md` later; nothing now.
- Rechecked before the push. `ask-on-pages` merged on 12/31/2026 during this change's branch review ([Keep Questions on Pages](https://github.com/jedibatman/agent-office/pull/56)); it was merged into this branch without conflicts and the checks were run again.

## Assumptions

- The notes: if 0.4.0 isn't published when this merges, its notes gain a line; otherwise the next stable release's notes carry it.
- The browser tests run here on the newest Chromium already installed, since the one the repo pins isn't on this Mac. The pull request's Linux run uses the pinned one, and the merge waits for it.
- No page is migrated, and agent sessions pick the new skill up as they do after any update.

## Owner's Answers

On the plan page, version 1, 12/31/2026: **Approve Plan**, with every choice as recommended.

| Question | Answer | Decision |
|---|---|---|
| How Should an Agent Mark the Picture? | A Mark on the Picture | D1 |
| Which Picture Should Open First? | The First One, Before | D2 |
| Should the Card Say Which Picture It Shows? | Name It | D3 |
| Can a Picture That Stands Alone Be Marked Too? | No, Refuse It | D4 |
| Should a New Order Clear Your Pick? | Keep My Pick | D5 |

The approval covers building the change and archiving it on its branch once review is clean. The push, the pull request and the merge get their own page.

## Acceptance Record

Run on 12/31/2026 at `ec8acd8b`, on a Mac.

| Check | Result |
|---|---|
| `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` | Clean |
| `cargo test` | 1,106 passed, 0 failed |
| `pnpm --dir web typecheck`, `pnpm --dir web build` then `cargo build` | Clean |
| `pnpm --dir web test` | 699 passed |
| `pnpm --dir web e2e`, with the older Chromium that Assumptions names, in four shards | 714 of 717 passed. `find_in_page_reveals_a_folded_line`, `report_with_script_onerror_and_javascript_link_runs_nothing` and `markdown_report_renders_table_in_shadow_root` failed, and fail the same way on `main` (`fe2f19ac`) with that browser |
| `pnpm --dir web design:lint` | 0 errors |
| `sh scripts/docs/check-links.sh`, `openspec validate add-cover-frame --strict` | Clean |

**Run again** at `43497f0f`, after `main` with `ask-on-pages` was merged in and the change archived: `cargo test` 1,132 passed, 0 failed; web unit tests 701 passed; browser suite 716 of 719, with the same three failures; formatting, clippy, type check, both builds, design lint (0 errors), links and `openspec validate --all --strict` clean.

**The skill's own example**, read from `SKILL.md` and published by the built CLI to a service on a scratch home, with real pictures: the card shows After and says "After, 2 of 2", its button is described by the picture's `alt` and those words, and the full-size view opens on Before. A second version with the two frames swapped kept the pick, also after a reload, and the card said "After, 1 of 2". A second `cover` was refused (exit 3) at `questions[0].options[1].images[1].cover`. The old example on `main` shows "2 frames" and opens on After.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| 1 | Fresh plan reviewer (12/31/2026) | 3: (1) the as-listed hash would have counted `cover`, which no stored hash has, so a pick made in an out-of-date tab was cleared; (2) work restored on the same version never reaches `carryOver`, so old hashes lived on and a later new order cleared the pick; (3) a corner in two spans is read out as "After , 2 of 2". 5 minor: `data-ao-ui` on the new words, a name and scenario for the pre-fill test, which cover a block's refusal names, an example path changed for no reason, words in `DESIGN.md` that a test needs | All fixed: D5 rewritten with two steps and its one remaining case; D3 and Interfaces for the corner; the spec and tasks to match |
| 2 | The same reviewer, over the fixes (12/31/2026) | None. 1 minor: refreshing work stored without a creation time could hide a change | Fixed: only work with this page's creation time is refreshed |
| Group 1 | Task reviewer (12/31/2026) | None. 1 minor: a test helper's comment | Comment reworded |
| Group 2 | Task reviewer (12/31/2026) | 1: no test held the version check in `start()`, without which a pick stays on a question a newer version rewrote (the code was right). 1 minor: a comment there | Closed by a test, `stored_work_from_an_older_version_keeps_its_prints_to_compare`, seen failing with the check removed; comment reworded |
| Group 3 | Task reviewer (12/31/2026) | None. 6 minor: words in the skill and the guide that said a little too much or too little, two loose checks in the skill's test, and the bullet's place missing from D6 | All fixed |
| Branch, tier T2 | 4 independent reviewers (12/31/2026) | None from any of them, so nothing went to a verifier. 5 minor: work the new UI stored can lose its pick in an old tab (raised by 3); the pull request text said unmarked pages behave as before (3); `main` had moved (2); no test held the title in the refreshed prints (1); a relative link in the pull request text (1) | The first is recorded in D5 and Risks, since the old build can't be changed; the texts are fixed; `main` is merged and the checks run again; `restored_plan_approval_outlives_an_unchanged_version` added, seen failing without the title |
