## ADDED Requirements

### Requirement: Hosts That Can't Be Reopened
A session whose host can't be reopened unattended SHALL be held back with reason `no_resume`, checked again after 30 s at the soonest, with its answers still Held. Codex is one until its own reopen change.

#### Scenario: Codex session (`runner_holds_back_a_host_without_resume`)
- **WHEN** the setting is on and an eligible answer is held for a closed Codex session
- **THEN** no run starts, no `codex` process starts, and the log names `no_resume`
