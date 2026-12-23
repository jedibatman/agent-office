## MODIFIED Requirements

### Requirement: Code Colours From the GitHub Themes
Syntax colours SHALL come from Shiki's `github-light-default` theme in light mode and `github-dark-default` in dark mode, named in one setting, a recorded exception to the rule that every colour is a design token. Every foreground the code views can draw from a theme SHALL meet 4.5:1 on `surface` and on the added and removed line tints of its mode. Code under a comment highlight SHALL draw in `ink`, since theme colours aren't checked on `highlight`.

#### Scenario: Theme colours pass (`code_theme_meets_contrast`)
- **WHEN** every foreground colour of each theme, other than those of rules that pair it with a background of their own and are drawn plain because it is unreadable without it, is computed against `surface`, `diff-added` and `diff-removed` of the theme's mode
- **THEN** each meets 4.5:1

#### Scenario: Highlighted code is ink (`comment_highlight_draws_code_in_ink`)
- **WHEN** `web/src/comment/highlight.css` is read
- **THEN** its `::highlight(ao-comment)` rule sets `background-color: var(--ao-highlight)` and `color: var(--ao-ink)`

### Requirement: Comments in the Design
`DESIGN.md`'s Components section SHALL describe comments: an item's icons, the Comment control, the compose box and its Ask form, the highlight states (idle, hover ring, pinned underline, the awaiting clock, the unseen-reply dot), the item marker, dashed when Outdated, the thread card on hover and pinned, the Ask pill, the Comments index and the bottom sheet, with their placement, elevation and timings. Styles SHALL use only `--ao-*` properties; the Icons section SHALL name the icons.

#### Scenario: Design covers comments (`design_md_covers_comments`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section has a Comments heading naming the item icons, the Comment control, the compose box, the hover ring, the pinned underline, the item marker, Outdated, the thread card, the Ask pill, the Comments index and the bottom sheet, and its Icons section names the icons of Comment, Ask and the awaiting clock
