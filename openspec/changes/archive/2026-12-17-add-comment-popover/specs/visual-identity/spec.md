## ADDED Requirements

### Requirement: Comment Ring Contrast
In light and in dark, the `waiting` colour SHALL have a contrast ratio of at least 3:1 on `highlight`, so the hover ring and the awaiting clock read on a comment highlight, as non-text marks.

#### Scenario: Ring on highlight (`comment_ring_meets_contrast`)
- **WHEN** `waiting` on `highlight` is computed from the tokens in both modes
- **THEN** each is at least 3:1

### Requirement: Comments in the Design
`DESIGN.md`'s Components section SHALL describe report comments: the Comment control, the compose box, the highlight states (idle, hover ring, pinned underline, the awaiting clock, the unseen-reply dot), the thread card on hover and pinned, the Comments index and the bottom sheet, with their placement, elevation and timings. Their styles SHALL use only `--ao-*` custom properties, and their icons SHALL be named in its Icons section.

#### Scenario: Design covers comments (`design_md_covers_comments`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section has a Comments heading naming the Comment control, the compose box, the hover ring, the pinned underline, the thread card, the Comments index and the bottom sheet, and its Icons section names the icons of the Comment control and the awaiting clock
