# visual-identity Specification

## Purpose

How agent-office looks and stays consistent: the `DESIGN.md` document and its tokens, the Blueprint theme in light and dark with tested contrast, the icon and tooltip rules, the pros and cons markers, and the app icon used as the browser favicon and the notifier helper's macOS icon.

## Requirements

### Requirement: Design Document
The repo SHALL keep its design in `DESIGN.md` at its root, in the Google Labs DESIGN.md format (`version: alpha`): design tokens in YAML front matter, with colours in `light` and `dark` groups, and prose sections in the format's order. `pnpm --dir web design:lint` SHALL report no errors for it.

#### Scenario: Both modes defined (`design_md_front_matter_parses_with_both_modes`)
- **WHEN** the front matter of `DESIGN.md` is parsed
- **THEN** `colors.light` and `colors.dark` hold the same token names, including every Blueprint token

### Requirement: Stylesheet Mirrors the Tokens
Every colour the web UI uses SHALL come from a `--ao-*` custom property in `web/src/theme.css`, whose light and dark values SHALL equal the tokens in `DESIGN.md`, except syntax colours, which come from the code themes (Code Colours From the GitHub Themes). No stylesheet or component style SHALL name a raw colour.

#### Scenario: Values match (`theme_css_matches_design_md`)
- **WHEN** each colour token in `DESIGN.md` is compared with its `--ao-*` property for the same mode
- **THEN** they are equal

#### Scenario: No raw colours (`css_uses_only_theme_properties`)
- **WHEN** `app.css`, `report.css`, `code/code.css` and every component style are scanned
- **THEN** none holds a hex, `rgb(`, `hsl(` or named colour

### Requirement: Contrast
In light and in dark, body, secondary, link and danger text SHALL have a contrast ratio of at least 4.5:1 on the page background, surfaces, striped rows and hovered rows, and body and secondary text on diff tints; text on primary, waiting, danger, working, highlights and the top bar at least 4.5:1; control borders, the working dot and the waiting colour at least 3:1 on the same backgrounds, the focus ring inside the top bar at least 3:1 on it, and every series colour at least 3:1 on surfaces.

#### Scenario: Pairs pass (`design_tokens_meet_contrast`)
- **WHEN** every listed pair, `ink` and `muted` on `diff-added` and `diff-removed` included, is computed from the tokens in both modes
- **THEN** each meets its minimum

### Requirement: Icons
The UI SHALL draw its icons from Lucide as SVG elements built from icon nodes, never from HTML strings. An icon beside a word SHALL be hidden from assistive technology; an icon alone SHALL be named by its control or cell and SHALL show a tooltip on pointer rest, and on keyboard focus when it is a control, that can be dismissed with Escape and stays while the pointer is on it.

#### Scenario: Elements, not markup (`icon_renders_svg_elements_from_lucide_nodes`)
- **WHEN** an icon is rendered without a label
- **THEN** it is an `<svg>` of `path` and shape elements with `stroke="currentColor"` and `aria-hidden="true"`

#### Scenario: Tooltip rules (`tip_hides_on_leave_blur_and_escape`)
- **WHEN** a tooltip is shown by rest and then the pointer leaves, and again by focus and then Escape is pressed
- **THEN** it hides each time

### Requirement: Pros and Cons Markers
Each pro on an option card SHALL start with a plus in the working colour and each con with a minus in the danger colour, in place of list bullets, hidden from assistive technology.

#### Scenario: Coloured markers (`pros_and_cons_have_coloured_markers`)
- **WHEN** an options page with pros and cons is shown, in light and in dark
- **THEN** each pro's marker is a plus in `working`, each con's a minus in `danger`, with empty alternative text and no list bullet

### Requirement: App Icon
The browser UI SHALL link the app icon as SVG files served from `/assets/`, a full mark and a small mark for 16 px. The notifier helper bundle SHALL carry the same mark as `Contents/Resources/AppIcon.icns`, named by `CFBundleIconFile`.

#### Scenario: Favicon links (`build_links_svg_icons_from_assets`)
- **WHEN** the web UI is built
- **THEN** `index.html` links an `/assets/*.svg` icon with `sizes="any"` and one with `sizes="16x16"`

#### Scenario: Notifier icon (`notifier_plist_names_app_icon_and_icns_exists`)
- **WHEN** the notifier's `Info.plist` and `macos/notifier/AppIcon.icns` are checked
- **THEN** the plist names `AppIcon` and the file is an `icns` file

### Requirement: Reduced Motion
Under `prefers-reduced-motion: reduce` the UI SHALL run no transitions or animations, skeletons and the card grid's moves included.

#### Scenario: Motion off (`reduced_motion_turns_transitions_off`)
- **WHEN** the list, a page card, a dialog and the card grid are shown with reduced motion emulated
- **THEN** their computed transition and animation durations are zero

### Requirement: Series Colours
`DESIGN.md` SHALL define eight categorical series colours, `series-1` to `series-8`, in both `light` and `dark`, mirrored as `--ao-series-1` to `--ao-series-8` in `web/src/theme.css`. Charts SHALL take series colours in that fixed order, never cycled, and SHALL use them only for chart marks, legend swatches and read-out swatches; text SHALL stay in text tokens.

#### Scenario: Series tokens in both modes (`design_md_has_series_colours`)
- **WHEN** the front matter of `DESIGN.md` is parsed
- **THEN** `colors.light` and `colors.dark` each hold `series-1` to `series-8`, and `theme.css` holds the same values under `--ao-series-1` to `--ao-series-8`

### Requirement: Block Controls in the Design
`DESIGN.md` SHALL describe the block controls (multi-pick cards, text field and area, number box, slider, date box, switch, row picks, folded group, invalid and required states) and the three callout tones from the design's tokens, plus one `caution` colour for `warning`, `warning` distinct from the waiting amber and every callout distinct from the app's own banners. Their styles SHALL use only `--ao-*` custom properties. The `blocks` type SHALL have its own Lucide icon, named "Blocks page".

#### Scenario: Design covers the controls (`design_md_covers_block_controls`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section names each block control and the callout tones, and the warning tone's colour is not the waiting colour

#### Scenario: Blocks icon (`blocks_type_has_its_icon`)
- **WHEN** a blocks page is listed
- **THEN** its type cell shows the blocks icon named "Blocks page"

### Requirement: Threads in the Design
`DESIGN.md`'s Components section SHALL describe threads (the group under a first message, and how an agent reply is marked apart from the owner's entries), the Replying To chip and the reply pill, using existing tokens or new ones defined in both modes. The pill SHALL be described apart from toasts: it sits at the bottom edge, not the bottom right, and means "here, on this page".

#### Scenario: Design covers threads (`design_md_covers_threads`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section has a Threads heading naming the agent reply mark, the Replying To chip and the reply pill, and any new `--ao-*` property is defined in both modes in `web/src/theme.css`

### Requirement: Layout Tokens
`DESIGN.md` SHALL define the page column's widths and the text measure as spacing tokens, `content-max` (64 rem), `content-max-wide` (80 rem), `content-max-wider` (100 rem) and `text-max` (64 rem), mirrored as `--ao-*` properties of the same values in `web/src/theme.css`, and its Layout section SHALL say at which window widths each column width applies.

#### Scenario: Tokens match (`design_md_has_layout_tokens`)
- **WHEN** the spacing tokens in `DESIGN.md` and the `--ao-*` properties in `theme.css` are read
- **THEN** both hold `content-max` 64rem, `content-max-wide` 80rem, `content-max-wider` 100rem and `text-max` 64rem

### Requirement: Code Colours From the GitHub Themes
Syntax colours SHALL come from Shiki's `github-light-default` theme in light mode and `github-dark-default` in dark mode, named in one setting, a recorded exception to the rule that every colour is a design token. Every foreground the code views can draw from a theme SHALL meet 4.5:1 on `surface` and on the added and removed line tints of its mode. Code under a comment highlight SHALL draw in `ink`, since theme colours aren't checked on `highlight`.

#### Scenario: Theme colours pass (`code_theme_meets_contrast`)
- **WHEN** every foreground colour of each theme, other than those of rules that pair it with a background of their own and are drawn plain because it is unreadable without it, is computed against `surface`, `diff-added` and `diff-removed` of the theme's mode
- **THEN** each meets 4.5:1

#### Scenario: Highlighted code is ink (`comment_highlight_draws_code_in_ink`)
- **WHEN** `web/src/comment/highlight.css` is read
- **THEN** its `::highlight(ao-comment)` rule sets `background-color: var(--ao-highlight)` and `color: var(--ao-ink)`

### Requirement: Diff Line Tints
`DESIGN.md` SHALL define `diff-added` and `diff-removed` in both `light` and `dark`, mirrored as `--ao-diff-added` and `--ao-diff-removed` in `web/src/theme.css`, for the background of added and removed diff rows. `ink` and `muted` SHALL meet 4.5:1 on both tints in both modes. A changed row SHALL also carry a 3 px edge in `working` (added) or `danger` (removed), and its `+` or `-` mark, the patch's own text, in `ink`.

#### Scenario: Tints in both modes (`design_md_has_diff_tints`)
- **WHEN** the front matter of `DESIGN.md` is parsed
- **THEN** `colors.light` and `colors.dark` each hold `diff-added` and `diff-removed`, and `theme.css` holds the same values

### Requirement: Code and Diffs in the Design
`DESIGN.md`'s Components section SHALL describe the code view (rows, line numbers, Copy, Show All, the plain first draw) and the diff view (file header, marks and tints, the unchanged-lines marker, Split, collapsed files), and its Colors section SHALL record the code-colour exception. Their styles SHALL use only `--ao-*` custom properties.

#### Scenario: Design covers the code view (`design_md_covers_code_view`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section has a Code heading naming line numbers, Copy and Show All, and its Colors section names `github-light-default` and `github-dark-default` as the exception

#### Scenario: Design covers the diff view (`design_md_covers_diff_view`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section has a Diffs heading naming the file header, the unchanged-lines marker, Split and the diff tints

### Requirement: Comment Ring Contrast
In light and in dark, the `waiting` colour SHALL have a contrast ratio of at least 3:1 on `highlight`, so the hover ring and the awaiting clock read on a comment highlight, as non-text marks.

#### Scenario: Ring on highlight (`comment_ring_meets_contrast`)
- **WHEN** `waiting` on `highlight` is computed from the tokens in both modes
- **THEN** each is at least 3:1

### Requirement: Comments in the Design
`DESIGN.md`'s Components section SHALL describe comments: an item's icon, the Comment control, the compose box, the highlight states (idle, hover ring, pinned underline, the awaiting clock, the unseen-reply dot), the item marker, dashed when Outdated, the thread card on hover and pinned, the Ask pill, the Comments index and the bottom sheet, with their placement, size, elevation and timings. Styles SHALL use only `--ao-*` properties; the Icons section SHALL name the icons.

#### Scenario: Design covers comments (`design_md_covers_comments`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section has a Comments heading naming the item icon, the Comment control, the compose box, the hover ring, the pinned underline, the item marker, Outdated, the thread card, the Ask pill, the Comments index and the bottom sheet, and its Icons section names the icons of Comment and the awaiting clock

### Requirement: Mock-Ups in the Design
`DESIGN.md`'s Components section SHALL describe mock-ups: the thumbnail on a card (its box, the frame count, the enlarge affordance), the image block, the full-size view (heading, frame buttons, caption, Previous and Next, Pick This and its pressed state, Close), the missing and failed states, and the preview's image icon. Their styles SHALL use only `--ao-*` custom properties, and the image itself SHALL be the only colour not from a token.

#### Scenario: Design covers mock-ups (`design_md_covers_mockups`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section has a Mock-Ups heading naming the thumbnail, the full-size view, frames, Pick This and the preview icon

### Requirement: Rewriting Tag and Banner Documented
`DESIGN.md` SHALL describe the Rewriting tag (outlined in `primary`, no fill) and the banner of a page being rewritten: its words, the agent's reason under them, and the form greyed as on a closed page.

#### Scenario: Documented (`design_md_covers_rewriting`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** it describes the Rewriting tag and the banner

### Requirement: Change Tints
`DESIGN.md` SHALL define `change-added` and `change-removed` in both `light` and `dark`, mirrored as `--ao-change-added` and `--ao-change-removed` in `web/src/theme.css`, for added and removed text in a rendered diff. `ink`, `muted` and `primary` SHALL meet 4.5:1 on both in both modes. `DESIGN.md`'s Diffs section SHALL describe the Rendered view: its button, how changed words and blocks are marked without relying on colour, and Split.

#### Scenario: Contrast (`change_tints_meet_contrast`)
- **WHEN** `ink`, `muted` and `primary` on each tint are computed from the tokens in both modes
- **THEN** each is at least 4.5:1, and `theme.css` holds the same values as `DESIGN.md`

#### Scenario: Documented (`design_md_covers_rendered_diffs`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Diffs section names Rendered, both tints, underlined and struck-through words, and the `+` and `−` beside blocks
