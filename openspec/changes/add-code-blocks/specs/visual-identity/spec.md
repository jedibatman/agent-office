## MODIFIED Requirements

### Requirement: Stylesheet Mirrors the Tokens
Every colour the web UI uses SHALL come from a `--ao-*` custom property in `web/src/theme.css`, whose light and dark values SHALL equal the tokens in `DESIGN.md`, except syntax colours, which come from the code themes (Code Colours From the GitHub Themes). No stylesheet or component style SHALL name a raw colour.

#### Scenario: Values match (`theme_css_matches_design_md`)
- **WHEN** each colour token in `DESIGN.md` is compared with its `--ao-*` property for the same mode
- **THEN** they are equal

#### Scenario: No raw colours (`css_uses_only_theme_properties`)
- **WHEN** `app.css`, `report.css`, `code/code.css` and every component style are scanned
- **THEN** none holds a hex, `rgb(`, `hsl(` or named colour

## ADDED Requirements

### Requirement: Code Colours From the GitHub Themes
Syntax colours SHALL come from Shiki's `github-light-default` theme in light mode and `github-dark-default` in dark mode, named in one setting, a recorded exception to the rule that every colour is a design token. Every foreground the code views can draw from a theme SHALL meet 4.5:1 on `surface` and on the added and removed line tints of its mode.

#### Scenario: Theme colours pass (`code_theme_meets_contrast`)
- **WHEN** every foreground colour of each theme, other than those its rules pair with a background of their own, is computed against `surface`, `diff-added` and `diff-removed` of the theme's mode
- **THEN** each meets 4.5:1

### Requirement: Diff Line Tints
`DESIGN.md` SHALL define `diff-added` and `diff-removed` in both `light` and `dark`, mirrored as `--ao-diff-added` and `--ao-diff-removed` in `web/src/theme.css`, for the background of added and removed diff rows. `ink` and `muted` SHALL meet 4.5:1 on both tints in both modes. A changed row SHALL also carry a 3 px edge in `working` (added) or `danger` (removed) and its `+` or `−` mark in `ink`.

#### Scenario: Tints in both modes (`design_md_has_diff_tints`)
- **WHEN** the front matter of `DESIGN.md` is parsed
- **THEN** `colors.light` and `colors.dark` each hold `diff-added` and `diff-removed`, and `theme.css` holds the same values

#### Scenario: Tints pass (`design_tokens_meet_contrast`)
- **WHEN** every listed pair, now with `ink` and `muted` on `diff-added` and `diff-removed`, is computed from the tokens in both modes
- **THEN** each meets its minimum

### Requirement: Code and Diffs in the Design
`DESIGN.md`'s Components section SHALL describe the code view (rows, line numbers, Copy, Show All, the plain first draw) and the diff view (file header, marks and tints, the unchanged-lines marker, Split, collapsed files), and its Colors section SHALL record the code-colour exception. Their styles SHALL use only `--ao-*` custom properties.

#### Scenario: Design covers the code view (`design_md_covers_code_view`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section has a Code heading naming line numbers, Copy and Show All, and its Colors section names `github-light-default` and `github-dark-default` as the exception

#### Scenario: Design covers the diff view (`design_md_covers_diff_view`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section has a Diffs heading naming the file header, the unchanged-lines marker, Split and the diff tints
