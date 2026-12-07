## ADDED Requirements

### Requirement: Series Colours
`DESIGN.md` SHALL define eight categorical series colours, `series-1` to `series-8`, in both `light` and `dark`, mirrored as `--ao-series-1` to `--ao-series-8` in `web/src/theme.css`. Charts SHALL take series colours in that fixed order, never cycled, and SHALL use them only for chart marks, legend swatches and read-out swatches; text SHALL stay in text tokens.

#### Scenario: Series tokens in both modes (`design_md_has_series_colours`)
- **WHEN** the front matter of `DESIGN.md` is parsed
- **THEN** `colors.light` and `colors.dark` each hold `series-1` to `series-8`, and `theme.css` holds the same values under `--ao-series-1` to `--ao-series-8`

## MODIFIED Requirements

### Requirement: Contrast
In light and in dark, body, secondary, link and danger text SHALL have a contrast ratio of at least 4.5:1 on the page background, on surfaces, on striped rows and on hovered rows; text on primary, waiting, danger, working, highlights and the top bar at least 4.5:1; control borders, the working dot and the waiting colour at least 3:1 on the same backgrounds, the focus ring inside the top bar at least 3:1 on it, and every series colour at least 3:1 on surfaces.

#### Scenario: Pairs pass (`design_tokens_meet_contrast`)
- **WHEN** every listed pair is computed from the tokens in both modes
- **THEN** each meets its minimum
