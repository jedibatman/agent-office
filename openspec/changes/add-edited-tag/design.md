## Context

`Draft.vue` shows a draft's text from staged work (`text(d)`): your edit when there is one, else the agent's. Its card head holds the target tag, the New or Changed mark, and the Comment and Ask icons.

## Decisions

- **D1 (owner, 12/23/2026): an outlined tag reading "Edited", right after the target tag.** It is the target tag's own style (`.tag`) with the head's 8 px gap. The New or Changed mark stays at the head's right, where it is on every card, while there is room. Passed over: no tag.
- **D2: it shows whenever the draft's text differs from the agent's,** the same test that keeps comments off your words. So it stays on the read-only form after you submit an edit, and on an edit picked again from your last answer, and it goes when you type the agent's text back. It says whose words these are, not whether they were sent.
- **D3: it stays while the Earlier Edits tab is open.** It is about the draft, not about the list; an earlier edit alone brings no tag.

## Risks / Trade-offs

- **A phone-width window:** under about 375 px the tag wraps beside a target like Release Note. From there to about 440 px a Changed mark does instead, to the left of a second row. Either moves the card's text down 28 px, once, on the first key you type. Wider, nothing moves.

## Review Record

| Round | Reviewer | Material Findings | Outcome |
|---|---|---|---|
| Branch | Fresh reviewer (T1) over `ee688301` | None: "No further material findings" | Four minor ones taken: which tag wraps at which width, D3 in the spec and the test, and two roadmap wordings |

## Validation Record

Run on 12/24/2026 over `main` at `b85b3d04`.

| Check | Result |
|---|---|
| `edited_tag_shows_while_the_text_is_yours` before the tag | Failed: no Edited tag after the first key |
| `pnpm --dir web typecheck` | No errors |
| `pnpm --dir web test` | 519 passed |
| `pnpm --dir web build`, `cargo build` | Built |
| `cargo test` | 994 passed |
| `pnpm --dir web e2e`, as eight shards side by side | 515 passed |
| `pnpm --dir web design:lint` | No errors |
| `sh scripts/docs/check-links.sh` | No broken links |
| `openspec validate --all --strict` | All passed |
| By eye at 1,200, 900, 340 and 320 px, light and dark | Beside the target tag; with Changed at the head's right and the icons clear |
