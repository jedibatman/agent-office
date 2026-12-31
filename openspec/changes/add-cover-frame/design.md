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

The owner decides D1 to D5 on the plan page. Each is written as recommended; the Owner's Answers section records what was picked.

### D1. The Mark Is `"cover": true` on a Frame

As an album's cover is one of its pictures, out of order and still in its place. It sits on the frame it is about, so it moves with the frame when the list is reordered, and all three places that take `images` read one shape.

Passed over: a field beside `images` naming the shown frame, such as `"cover": "After"`. Two marks would then be impossible rather than refused. But the name can point at no frame, so there is still one mistake to refuse; it goes stale when a label is reworded; and it needs adding to every shape that holds `images`. What would change this: frames gaining a second mark, which would favour naming them from outside.

A second cover is refused at its own path. A cover on an only frame is accepted and does nothing, since the card shows that frame anyway. `false` is accepted and means nothing, as `recommended: false` does.

### D2. The Full-Size View Opens on the First Frame

Always, whichever frame the card shows, on opening and on stepping. So the reader sees Before, then After, which is what the owner asked for. The cost: the picture you press isn't the first you see. D3 makes up for it, the frame buttons show where you are, and pressing 2 or After gets there.

Passed over: opening on the frame you pressed. It is what a picture button does elsewhere, but the reader then starts at the end and has to go back, which is most of what bothered the owner.

### D3. The Card Names a Marked Cover

"After, 2 of 2" in the corner, in place of "2 frames". It says which picture this is and that another comes before it, so D2 is no surprise. Only on a card with a mark, so other cards don't change. A long label (up to 40 characters) is cut short with an ellipsis; the place never is. The words stay part of the button's description, not its name (`add-option-mockups` D19), and carry `data-ao-ui`.

### D4. An `image` Block Takes No Cover

Its frame buttons are on the page, so listed in order it shows Before with After one press away: the reading order wanted. A mark would start it at the end. It is refused rather than ignored, so an agent that sets one learns it does nothing. Allowing it later breaks no page; taking it back would.

### D5. Order and Cover Are No Change

The hash of an item leaves out `cover` and takes the frames of each `images` list sorted by label, compared by code unit. The labels of two or more frames differ, so the order is always settled. The pictures, their `alt` and their `label` still count: another picture or another word clears the pick, as today.

This holds on pages that mark none too: a new order alone no longer clears a pick there. It is the one way such a page behaves differently.

**Work saved before this.** A browser can hold picks whose stored hash has the frames as listed. Under the new hash, Now and Later would come out as Later and Now, and the update itself would clear the pick. So `carryOver` also accepts the hash as it was made before: an item is unchanged when either matches. What is stored from then on is the new hash. An old hash can't match a page whose frames differ, since it covers them whole.

### D6. The Skill Says It Once

The Frames bullet: list frames in the order they happened, and mark the one the card should show. The section's example lists Before, then After with the mark. The `image` row and the Next Rounds bullet say what they need to (D4, D5).

## Interfaces

### Group 1: The Store

- `ImageRef` in `crates/ao-core/src/shapes.rs` gains `#[serde(default)] pub cover: bool`.
- `check_images(at, images)`: a second `cover` fails at `{at}.images[{i}].cover`. The `Block::Image` arm then refuses any cover at `{at}.images[{i}].cover`.

### Group 2: The UI

Consumes `cover` in page data as published.

- `web/src/pages/shapes.ts`: `ImageRef.cover?: true`.
- `web/src/pages/defaults.ts`: `images()` sets `cover` to `true` or leaves it undefined, never `false`, so an item without one reads as it did.
- `web/src/mockups/MockupThumb.vue`: `frame` has no default; the frame drawn is `images[frame ?? <the cover's place, else 0>]`. The corner is two spans, the label (cut short) and the rest.
- `web/src/answer/staged.ts`: `fingerprints(data, title?)` hashes items as D5 says; `fingerprintsAsListed(data, title?)` as before. The change to an item is its own function over `images` and `options[].images`, not a rule in `sortedJson`, which also reads values keyed by an agent's ids.
- `web/src/answer/carry.ts`: `carryOver` compares with both.
- `MockupViewer.vue`, `MockupHost.vue`, `scope.ts`, `options.ts` and `ImageBlock.vue` don't change.

### Group 3: The Skill and Docs

Consumes the field name and refusals of group 1, and the words of group 2.

## Rule Mistakes Out

1. **Mistakes made impossible, and what catches the rest.** One shape for every place, so the mark can't work on options and be forgotten on asks. The store refuses two covers and one where it does nothing. An agent that marks none gets today's card. Nothing can catch an agent that still lists After first with no mark: that page is valid and looks as pages do today. The skill's example and a test on its text are what there is.
2. **Is the code it copies worth copying?** The check follows `check_images`' own loop, and the optional flag follows `recommended`. Both are sound.
3. **Does anything take judgment to use safely?** Which picture is the most useful one, which the skill already asks agents to judge. The second hash in D5 is easy to delete as dead code, so a test holds it.

## Review Focus

Whether anything can lose or wrongly keep a pick: the two hashes, frames that share a picture, an `image` block's inputs after it, a plan verdict, and the pre-fill from the last answer. Pages with no mark drawing exactly as now. The corner's words at 320 px and in the button's description.

## Risks

- **An open tab from before the update** ignores the mark and shows the first frame, which on a new page is Before. It says it is out of date and offers Reload.
- **An older Agent Office** can't read a page with a mark, as with any new field. Nothing installs an older version by itself except the guard that puts the last one back when a new one can't start, and then no such page exists yet.

## Ordering and Overlap

- **[Let a Page Change Its Type](https://github.com/jedibatman/agent-office/pull/55), open on 12/31/2026:** ordering dependency. It changes `carry.ts`, `staged.ts`, `MockupViewer.vue`, `SKILL.md`, `DESIGN.md` and `docs/guide.md`, and none of the requirements changed here. Implementation starts from `main` once it is merged.
- **`ask-on-pages`, not merged:** conflict risk in `SKILL.md`, `DESIGN.md`, `docs/guide.md`, `docs/roadmap.md` and the release notes, in other sections.
- **Codex answers and waking:** shares `SKILL.md` later; nothing now.
- Rechecked before the push.

## Assumptions

- The notes: if 0.4.0 isn't published when this merges, its notes gain a line; otherwise the next stable release's notes carry it.
- The browser tests run here on the newest Chromium already installed, since the one the repo pins isn't on this Mac. The pull request's Linux run uses the pinned one, and the merge waits for it.
- No page is migrated, and agent sessions pick the new skill up as they do after any update.

## Owner's Answers

Waiting on the plan page.

## Acceptance Record

To be filled in as the work lands.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
