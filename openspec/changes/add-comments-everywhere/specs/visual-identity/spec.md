## MODIFIED Requirements

### Requirement: Comments in the Design
`DESIGN.md`'s Components section SHALL describe comments: an item's icons, the Comment control, the compose box and its Ask form, the highlight states (idle, hover ring, pinned underline, the awaiting clock, the unseen-reply dot), the item marker, dashed when Outdated, the thread card on hover and pinned, the Ask pill, the Comments index and the bottom sheet, with their placement, elevation and timings. Styles SHALL use only `--ao-*` properties; the Icons section SHALL name the icons.

#### Scenario: Design covers comments (`design_md_covers_comments`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section has a Comments heading naming the item icons, the Comment control, the compose box, the hover ring, the pinned underline, the item marker, Outdated, the thread card, the Ask pill, the Comments index and the bottom sheet, and its Icons section names the icons of Comment, Ask and the awaiting clock
