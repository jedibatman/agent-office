# session-wake Specification

## Purpose

Defines how a held answer reaches a Claude Code session that is idle but still open. M0 chose the mechanism (decision 0001: a background `wait`); M3 implements it.

## Requirements

### Requirement: Wake an Idle Open Session When a Mechanism Is Chosen
If decision record `docs/decisions/0001-wake-idle-session.md` names a mechanism, agent-office SHALL deliver a held answer to an idle Claude Code session that is still open, using that mechanism, in under 5 s, in the desktop app's Code tab.

#### Scenario: Idle Code-tab session is woken (manual: M3 task 5.2)
- **WHEN** decision record 0001 names a mechanism and an answer is held for a session that is open in the Code tab and idle
- **THEN** the session receives the answer in under 5 s without you sending a message

#### Scenario: Reliability bar for choosing a mechanism
- **WHEN** a candidate mechanism is tried 20 times in a row against an idle open Code-tab session
- **THEN** it qualifies only if every one of the 20 deliveries arrives in under 5 s

### Requirement: Waking Never Takes or Loses an Answer
A wake mechanism SHALL NOT mark an answer taken before the agent has actually read it, and SHALL NOT compete with the hooks for the same answer. An answer whose session closes before the wake SHALL remain held.

#### Scenario: Session closes before the wake (`killed_wait_leaves_answer_held`)
- **WHEN** a background wait or other wake is pending and the session closes first
- **THEN** the answer is still held afterwards

#### Scenario: Wake and hooks do not both take an answer (`hook_and_take_race_delivers_each_answer_once`)
- **WHEN** the wake fires while a hook is also delivering held answers
- **THEN** each answer is taken exactly once

### Requirement: Session Identity From Claude Code
agent-office SHALL identify the asking session by Claude Code's own `CLAUDE_CODE_SESSION_ID`, available to hooks and to Bash, without an add-on. Hooks read the stdin `session_id` first, which decision 0001 found always equal to it. M0 records whether the id stays the same across `--resume`, `/clear` and compaction, and M3 follows that record.

#### Scenario: Hooks and Bash see the session id (manual: decision 0001)
- **WHEN** a hook or a Bash command runs in a Code-tab or terminal session
- **THEN** `CLAUDE_CODE_SESSION_ID` is set and names that session

### Requirement: Hook Delivery Points Follow the Decision Record
Decision record 0001 shows all four hooks fire and their injected text reaches the model in the Code tab and the terminal. agent-office SHALL deliver held answers through UserPromptSubmit, PostToolUse and Stop in both places. SessionStart SHALL take none: it registers the session and gives advice (see `claude-code-plugin`), because the agent can act on answers only once a turn runs.

#### Scenario: Running turn (`post_tool_use_delivers_held_as_context`)
- **WHEN** an answer is held while a turn runs
- **THEN** the next UserPromptSubmit, PostToolUse or Stop hook delivers it, and the model sees it

#### Scenario: Session start (`session_start_records_and_takes_nothing`)
- **WHEN** a session with held answers starts or resumes
- **THEN** SessionStart takes nothing and says how many are held
