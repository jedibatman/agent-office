## MODIFIED Requirements

### Requirement: Hook Delivery Points Follow the Decision Record
Decision record 0001 shows all four hooks fire and their injected text reaches the model in the Code tab and the terminal. agent-office SHALL deliver held answers through UserPromptSubmit, PostToolUse and Stop in both places. SessionStart SHALL take none: it registers the session and gives advice (see `claude-code-plugin`), because the agent can act on answers only once a turn runs.

#### Scenario: Running turn (`post_tool_use_delivers_held_as_context`)
- **WHEN** an answer is held while a turn runs
- **THEN** the next UserPromptSubmit, PostToolUse or Stop hook delivers it, and the model sees it

#### Scenario: Session start (`session_start_records_and_takes_nothing`)
- **WHEN** a session with held answers starts or resumes
- **THEN** SessionStart takes nothing and says how many are held
