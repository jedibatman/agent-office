## Context

`widen-page-column` decision D4 sorted each part of a page into one of two kinds:
- **Text containers** were limited whole to `text-max` (64 rem): question and option cards, notes, the verdict, Answers and Messages, the message box, comment boxes, callouts, block inputs and banners.
- **Mixed boxes** spanned the column with only their text limited: draft cards, decision asks, plan sections and the result box. Even so, a draft's and an ask's heading, controls and editor were limited (`.draft > :not(.md)`, `.ask > :not(.field)`).

So in an 80 or 100 rem column the edges of a page's boxes no longer lined up. Edit Text sits in its own right-aligned row (`.draft-toggle`), so it moved to the 64 rem line with no margin under it. The browser's own style for `hr` centres it with `margin-inline: auto`, so a limited `hr` in a wider Markdown box sat off-centre.

## Goals / Non-Goals

**Goals:**
- One right edge for every box on a page.
- Text keeps today's 64 rem measure.
- Edit Text placed properly.
- A rule spans its box.

**Non-Goals:**
- Changing the column's widths or breakpoints.
- Changing charts, the page list or the Work Status board.
- Changing anything below 1,440 px, except Edit Text's move (D2).

## Decisions

- **D1 (12/17/2026, owner): every box spans the column; text inside it keeps 64 rem.** The owner chose this over keeping question pages at 64 rem, after seeing screenshots of both on a real draft page in a 1,640 px window. It replaces `widen-page-column` D4's "text containers, limited whole": those boxes now span the column and limit only the text inside them, as mixed boxes already did. Its D2 still holds: text never runs wider than 64 rem. A wide window shows space to the right of a box's text, inside the box.
- **D2 (12/17/2026, owner): Edit Text sits on the draft's title row.** It goes at the card's right edge, beside the draft's name. Its own row had no margin, so it sat against the text box below. On the title row it lines up with the card's other controls and keeps the card's spacing. With the toggle row gone, a draft's why line takes a small gap (`sm`) above the text box that follows it. In a narrow card a long name keeps the row and Edit Text wraps under it, still at the right.
- **D3: a Markdown rule spans its box.** `hr` joins `pre`, `table` and the code views as an element the text limit skips. With no `max-width`, its box fills the Markdown box, so it runs from edge to edge as it does on a laptop.
- **D4 (implementer's call): how text inside a box stops at 64 rem.**
  - Elements inside a box take `max-width: var(--ao-text-max)`, as Markdown's do.
  - A box whose own text runs to its edge (a box you type in, plain draft text) takes end padding of whatever it has beyond `text-max`: `padding-inline-end: max(<its padding>, calc(100% - var(--ao-text-max)))`. This is the trick the lines under Submit already use. The box spans, and its text wraps at 64 rem.
  - Short single-line controls (choice rows, tools, buttons) need no limit.

## Risks / Trade-offs

- A wide window shows empty space to the right of text inside every box, not only in mixed boxes. The owner accepted this in D1.
- The padding trick in a `textarea` leaves its caret and wrap at 64 rem, with the rest of the box empty. That is the same band the rendered text shows, so the box looks the same rendered and in edit mode.

## Migration Plan

This is styling only. It ships in the next release and reverts cleanly.

## Open Questions

None.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 (12/17/2026, branch at `d9f0a17`) | T1 fresh reviewer | None; 7 minors | All 7 fixed in `5906606`: dropped the no-op `hr` margin rule (D3 reworded); the 1,440 px wording names Edit Text's move; the text measure comment and `DESIGN.md` say the limit is on the text; the layout tests cover a page banner, the draft title row, the reply chip and the comment outbox; the title row wraps in a narrow card (checked at 360 px); a draft's why line keeps an `sm` gap above its text box; the rows table's note boxes take the end-padding limit and are in the text test |

## Acceptance Run

Run on 12/17/2026 at `5906606`, after the review fixes, a fresh `pnpm --dir web build` and `cargo build`:

| Check | Result |
|---|---|
| `pnpm --dir web typecheck` | Passed, no errors |
| `pnpm --dir web test` | 375 tests in 58 files passed |
| `pnpm --dir web build` | Built |
| `pnpm --dir web e2e` | 261 passed, none failed or skipped |
| `pnpm --dir web design:lint` | 0 errors, 16 warnings, 1 info (the same as `main`) |
| `sh scripts/docs/check-links.sh` | No broken links |
| `openspec validate fix-question-page-width --strict` | Valid |

Before the build, `boxes_span_the_column`, `edit_text_sits_on_the_title_row` and `markdown_rule_spans_its_box` failed on the old styling. A box-by-box comparison at 1,280 px, of every element on options, plan, decisions, draft, blocks, work, checks and report pages, found no change except Edit Text's move onto the title row (D2) and the content below it moving up 22 px in that card. That comparison predates the review fixes. Since then, a draft's why line has a gap of 8 px instead of 4 px above a text box, at every width (D2). The rows table's note boxes and the narrow-card wrap leave 1,280 px unchanged.

D4 calls made in the build:
- A box you type in (`textarea`, the blocks' one-line field, a rows table's note box), a page banner, plain draft text, and an answer's text and quote take the end-padding limit. An answer's text and quote use it rather than `max-width` so they still wrap below the row's tags; outbox text, which sits beside its state, keeps `max-width`.
- Heading rows span and only their headings take `max-width` (`.card-head > h2, h3`, the draft's title row, a plan's Other Decisions). Option labels, pros and cons, cost, block labels and hints, and the reply chip's quote take `max-width`; the chip's Clear sits at its right edge.
- The page list's Clear Closed result is a banner outside any page view, so it keeps `text-max` whole, as Status Lines Keep Their Width requires.
- A group block's head row keeps its whole limit: the group isn't one of the named boxes, and the row looks the same either way.
