## MODIFIED Requirements

### Requirement: Reduced Motion
Under `prefers-reduced-motion: reduce` the UI SHALL run no transitions or animations, skeletons and the card grid's moves included.

#### Scenario: Motion off (`reduced_motion_turns_transitions_off`)
- **WHEN** the list, a page card, a dialog and the card grid are shown with reduced motion emulated
- **THEN** their computed transition and animation durations are zero
