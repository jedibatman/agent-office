## Context

The main column is `.main { max-width: var(--ao-content-max) }` in `web/src/app.css`, with `--ao-content-max: 64rem` in `web/src/theme.css` and `content-max` in `DESIGN.md`'s spacing tokens. `.main` is a content box: the 64 rem is the width inside its 24 px side padding, so on a laptop the column, and the text in it, is 1,024 px wide at a 16 px root. Everything in a view takes the column's width unless it sets its own: the page list, the page view's cards, report boxes and their charts (measured by a ResizeObserver, 240 px tall). The finder, page previews (a 48 rem canvas), dialogs, toasts and the reply pill already set their own widths.

## Decisions

- **D1 (12/17/2026, owner): two steps.** The column is 64 rem below 1,440 px windows, as today, 80 rem from 1,440 px and 100 rem from 1,920 px. A small, known set of widths is easy to design and test, and the page list already reflows at any width. A fluid column and a single step were passed over.
- **D2 (12/17/2026, owner, with a measurement from the build): text keeps today's width; tables and code use the column.** Text stops at `text-max`, so nothing you read changes and nothing gets narrower, on a laptop or anywhere. Tables, code, the page list and the Work Status board use the whole column. A narrower 40 rem measure and full-width text were passed over. Which element counts as text is D4.
  - The owner's brief set `text-max` at 61 rem, reckoned as 64 rem less the 24 px padding on each side. Measured, the padding sits outside the 64 rem (see Context), so today's text is 64 rem wide, and 61 rem would have narrowed every page by 48 px on a laptop, against the rule this decision states. `text-max` is 64 rem, which keeps that rule. It is one token, so it can still move.
- **D3: separate tokens, not a stepped one.** `content-max` stays 64 rem, and `content-max-wide` (80 rem), `content-max-wider` (100 rem) and `text-max` (64 rem) join it. A token in `DESIGN.md` holds one value, so a stepped `content-max` would be true at only one width, and `theme.css` would have to redefine it inside media queries that `tokens.test.ts` doesn't read. With one value each, every token means one thing: `content-max` is the laptop column, which charts and the views that keep their width also use; `text-max` is the text measure, equal to it today but free to move on its own. Breakpoints are not tokens: a custom property can't be used in a media query.
- **D4 (implementer's call): what counts as text, and where the limit sits.** The owner's brief gave examples; the element by element classification below is the implementer's, checked in branch review.
  - **Text containers, limited whole,** so each looks exactly as it does today: the page header's title, lines and summary; banners (the page's and the page list's Clear Closed result) and the run banner; question cards and the option cards in them; notes; the plan's verdict; Answers and Messages; the message box; the report's comment bar, form and outbox; callouts; and a block input's parts (its head, help, controls and message, but not a rows table).
  - **Mixed boxes, text limited inside:** a box that can hold both text and wide content keeps the column's width and limits only its text. In the app that is Markdown's top-level elements other than `pre` and `table` (`.md > :not(pre, table)`); in a report it is `p`, lists, `dl`, `blockquote` and headings inside the shadow root (where `app.css` doesn't reach). Draft cards and decision asks are mixed: their heading, editor, tools and choices are limited (`.draft > :not(.md)`, `.ask > :not(.field)`), and their Markdown text is limited by the Markdown rule, so a draft's or ask's tables and code use the column. The same goes for plan sections, the result box, check details, block text and the Work Status board's next steps.
  - **The read-only and problem lines under Submit** span the row, so they always wrap below the buttons, and take end padding of whatever the row has beyond `text-max`, so their text stops there. A plain `max-width` would let them sit beside Submit in a wide column (found in the confirmation pass).
  - **`details` in a report is not limited,** so a folded log in `<details><pre>` takes the report's width; the paragraphs and lists inside it are limited by their own rules.
  - **Code or a table inside a list item or a blockquote is treated as text:** the list or blockquote is limited whole, so what it holds stops at `text-max` too.
  - Text in a padded box can be up to its padding wider than today, since the limit is on the text, not the box: a report paragraph is 974 px on a laptop and at most 1,024 px in a wider column.
- **D5 (implementer's call): the page header.** Its title and lines stop at `text-max`, and the Message and Delete buttons move to the column's right edge, as the list's toolbar controls do. In a laptop window nothing moves.
- **D6: charts stop at `content-max`.** A chart is 240 px tall whatever its width, so past 64 rem it only stretches. Its figure takes `max-width: var(--ao-content-max)`, and the ResizeObserver already redraws the plot at the width it is given.
- **D7: breakpoints in rem.** The steps are `width >= 90rem` and `width >= 120rem`, like the stylesheet's other `52rem` and `40rem` rules; at the default 16 px they are 1,440 and 1,920 px.
- **D8: what keeps its own width.** The finder (`min(64rem, …)`), page previews (a 48 rem canvas), dialogs, toasts, the reply pill and the narrow-window rules are untouched. Settings and the Not Paired screen take `content-max`, so they stay as they are; Waiting on You is a page list and widens.

## Risks / Trade-offs

- A card that holds mixed content (the result box, checks, decision asks, the blocks body, report boxes) is as wide as the column while its text stops at 64 rem, so a wide window shows space to the right of its text. That space is where its tables and code go.
- Text in a padded box can be up to 50 px wider than today (D4). Matching today to the pixel would need a different limit per box.
- Another branch, `feat/add-menu-bar-app`, also edited `app.css` and `DESIGN.md`. It merged into `main` (PR 8, 7396bb9) before this branch was cut, so this branch already holds its changes and nothing is left to reconcile. The `add-code-blocks` work also edits the roadmap; whichever merges second merges `main` in.

## Hands-On Check

Passed on 12/17/2026, on release `0.1.0-pre.883`, in the in-app browser.

| Window | Column (with padding) | Text | Code view |
|---|---|---|---|
| 1,280 px | 1,072 px (64 rem) | 990 px | 990 px |
| 1,500 px | 1,328 px (80 rem) | 1,024 px | 1,246 px |
| 2,000 px | 1,648 px (100 rem) | 1,024 px | 1,566 px |

The same day, the owner found question pages ragged on a wide window: question cards stopped at 64 rem while draft cards spanned the column. [`fix-question-page-width`](../2026-12-17-fix-question-page-width/) amends D4 so that every box spans the column. It was live-checked on `0.1.0-pre.896`.

