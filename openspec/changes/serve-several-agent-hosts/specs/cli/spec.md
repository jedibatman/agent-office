## MODIFIED Requirements

### Requirement: Quiet Sessions Say When They Can't Be Messaged
A line SHALL have `send_to` and `message` null and a `reason` when the session can't be messaged: `no_address` when it has no `host_ref` its host isn't built in, or its host's binding gives no address for it, else `moved_on` when `ref_moved_on` is true. Otherwise `reason` SHALL be null and both others set.

#### Scenario: Reasons (`quiet_sessions_give_a_reason_without_an_address`)
- **WHEN** three quiet sessions have no reference, a reference not in the host's form, and one a later session also has
- **THEN** their reasons are `no_address`, `no_address` and `moved_on`, each with `send_to` and `message` null

#### Scenario: Each host's own address (`quiet_session_line_uses_its_own_host`)
- **WHEN** lines are made for two quiet sessions with the same desktop reference, one of the host that gives it an address and one of a host this build doesn't know
- **THEN** the first has `send_to` and `message` set and the second has the reason `no_address`
