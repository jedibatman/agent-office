## ADDED Requirements

### Requirement: Layout Tokens
`DESIGN.md` SHALL define the page column's widths and the text measure as spacing tokens, `content-max` (64 rem), `content-max-wide` (80 rem), `content-max-wider` (100 rem) and `text-max` (64 rem), mirrored as `--ao-*` properties of the same values in `web/src/theme.css`, and its Layout section SHALL say at which window widths each column width applies.

#### Scenario: Tokens match (`design_md_has_layout_tokens`)
- **WHEN** the spacing tokens in `DESIGN.md` and the `--ao-*` properties in `theme.css` are read
- **THEN** both hold `content-max` 64rem, `content-max-wide` 80rem, `content-max-wider` 100rem and `text-max` 64rem
