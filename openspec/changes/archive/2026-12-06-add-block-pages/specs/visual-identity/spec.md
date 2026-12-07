## ADDED Requirements

### Requirement: Block Controls in the Design
`DESIGN.md` SHALL describe the block controls (multi-pick cards, text field and area, number box, slider, date box, switch, row picks, folded group, invalid and required states) and the three callout tones from the design's tokens, plus one `caution` colour for `warning`, `warning` distinct from the waiting amber and every callout distinct from the app's own banners. Their styles SHALL use only `--ao-*` custom properties. The `blocks` type SHALL have its own Lucide icon, named "Blocks page".

#### Scenario: Design covers the controls (`design_md_covers_block_controls`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section names each block control and the callout tones, and the warning tone's colour is not the waiting colour

#### Scenario: Blocks icon (`blocks_type_has_its_icon`)
- **WHEN** a blocks page is listed
- **THEN** its type cell shows the blocks icon named "Blocks page"
