## ADDED Requirements

### Requirement: Hosts That Can't Be Reopened
A session whose host can't be reopened unattended SHALL be held back with reason `no_resume`, checked again after 30 s at the soonest, with its answers still Held. Codex is one until its own reopen change.

The owner's consent SHALL cover only the hosts it was asked for. Consent given before Codex can be reopened covers Claude Code alone, so a later build SHALL ask again before it reopens a Codex session.

#### Scenario: Codex session (`runner_holds_back_a_host_without_resume`)
- **WHEN** the setting was turned on before Codex was supported, and an eligible answer is held for a closed Codex session
- **THEN** no run starts, no `codex` process starts, and the log names `no_resume`
