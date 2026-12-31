## ADDED Requirements

### Requirement: Change Tints
`DESIGN.md` SHALL define `change-added` and `change-removed` in both `light` and `dark`, mirrored as `--ao-change-added` and `--ao-change-removed` in `web/src/theme.css`, for added and removed text in a rendered diff. `ink`, `muted` and `primary` SHALL meet 4.5:1 on both in both modes. `DESIGN.md`'s Diffs section SHALL describe the Rendered view: its button, how changed words and blocks are marked without relying on colour, and Split.

#### Scenario: Contrast (`change_tints_meet_contrast`)
- **WHEN** `ink`, `muted` and `primary` on each tint are computed from the tokens in both modes
- **THEN** each is at least 4.5:1, and `theme.css` holds the same values as `DESIGN.md`

#### Scenario: Documented (`design_md_covers_rendered_diffs`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Diffs section names Rendered, both tints, underlined and struck-through words, and the `+` and `−` beside blocks
