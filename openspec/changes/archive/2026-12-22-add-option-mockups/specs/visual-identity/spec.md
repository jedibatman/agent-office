## ADDED Requirements

### Requirement: Mock-Ups in the Design
`DESIGN.md`'s Components section SHALL describe mock-ups: the thumbnail on a card (its box, the frame count, the enlarge affordance), the image block, the full-size view (heading, frame buttons, caption, Previous and Next, Pick This and its pressed state, Close), the missing and failed states, and the preview's image icon. Their styles SHALL use only `--ao-*` custom properties, and the image itself SHALL be the only colour not from a token.

#### Scenario: Design covers mock-ups (`design_md_covers_mockups`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section has a Mock-Ups heading naming the thumbnail, the full-size view, frames, Pick This and the preview icon
