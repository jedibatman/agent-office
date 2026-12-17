## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: Code Colours From the GitHub Themes
Syntax colours SHALL come from Shiki's `github-light-default` theme in light mode and `github-dark-default` in dark mode, named in one setting, a recorded exception to the rule that every colour is a design token. Every foreground the code views can draw from a theme SHALL meet 4.5:1 on `surface` and on the added and removed line tints of its mode. Code under a comment highlight SHALL draw in `ink`, since theme colours aren't checked on `highlight`.

#### Scenario: Theme colours pass (`code_theme_meets_contrast`)
- **WHEN** every foreground colour of each theme, other than those of rules that pair it with a background of their own and are drawn plain because it is unreadable without it, is computed against `surface`, `diff-added` and `diff-removed` of the theme's mode
- **THEN** each meets 4.5:1

#### Scenario: Highlighted code is ink (`comment_highlight_draws_code_in_ink`)
- **WHEN** `report.css` is read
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
