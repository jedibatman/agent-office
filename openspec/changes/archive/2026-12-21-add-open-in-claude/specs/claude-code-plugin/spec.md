## ADDED Requirements

### Requirement: Hook Sends the Desktop Session Id
Every hook SHALL send `CLAUDE_CODE_HOST_SESSION_ID` as the signal's `host_ref` when it is `local_` followed by 1 to 64 of `A-Za-z0-9-`. Unset or any other value SHALL be left out of the signal, and the hook SHALL carry on as before.

#### Scenario: Sent (`hook_sends_desktop_session_id`)
- **WHEN** a hook runs with `CLAUDE_CODE_HOST_SESSION_ID=local_0f1e2d3c`
- **THEN** the session's stored host reference is `local_0f1e2d3c`

#### Scenario: Left out (`hook_leaves_out_an_odd_desktop_id`)
- **WHEN** hooks run with the variable unset, empty, `cloud_1` and `local_a/b`
- **THEN** each hook exits 0, its signal is recorded, and no host reference is stored

### Requirement: Desktop Session Link
Claude Code's binding SHALL turn a host reference of the form `local_` followed by 1 to 64 of `A-Za-z0-9-` into the address `claude://claude.ai/epitaxy/<reference>` with the label `Open in Claude`, and give nothing for any other reference.

#### Scenario: Only desktop ids (`session_link_only_for_desktop_ids`)
- **WHEN** links are asked for `local_0f1e2d3c`, `local_`, `other_1`, `local_a_b` and `local_` followed by 65 letters
- **THEN** the first gives `claude://claude.ai/epitaxy/local_0f1e2d3c` labelled `Open in Claude`, and the others give nothing
