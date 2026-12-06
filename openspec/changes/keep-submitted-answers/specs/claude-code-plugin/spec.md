## ADDED Requirements

### Requirement: Skill States the Item-Id Contract
The agent-office skill SHALL tell agents that a question's, decision ask's or draft's id names the same item across rounds: keep an id in the next round only when the item still asks the same thing, and give it a new id when its meaning changes, so the owner's earlier picks carry only where they still answer.

#### Scenario: Skill says how ids carry across rounds (`skill_states_item_id_contract`)
- **WHEN** the plugin's SKILL.md is read
- **THEN** it contains `same thing` and `new id`
