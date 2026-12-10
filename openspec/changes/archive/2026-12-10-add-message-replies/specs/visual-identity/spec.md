## ADDED Requirements

### Requirement: Threads in the Design
`DESIGN.md`'s Components section SHALL describe threads (the group under a first message, and how an agent reply is marked apart from the owner's entries), the Replying To chip and the reply pill, using existing tokens or new ones defined in both modes. The pill SHALL be described apart from toasts: it sits at the bottom edge, not the bottom right, and means "here, on this page".

#### Scenario: Design covers threads (`design_md_covers_threads`)
- **WHEN** a test reads `DESIGN.md`
- **THEN** its Components section has a Threads heading naming the agent reply mark, the Replying To chip and the reply pill, and any new `--ao-*` property is defined in both modes in `web/src/theme.css`
