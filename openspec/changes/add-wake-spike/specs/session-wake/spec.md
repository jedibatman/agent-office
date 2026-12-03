# Spec Delta: Session Wake

## Purpose

Defines how a held answer reaches a Claude Code session that is idle but still open, and the honest fallback when no wake mechanism is reliable. M0 proves which mechanism can meet these requirements; M3 implements them.

## ADDED Requirements

### Requirement: Wake an Idle Open Session When a Mechanism Is Chosen
If decision record `docs/decisions/0001-wake-idle-session.md` names a mechanism, agent-office SHALL deliver a held answer to an idle Claude Code session that is still open, using that mechanism, in under 5 s, in the desktop app's Code tab.

#### Scenario: Idle Code-tab session is woken
- **WHEN** decision record 0001 names a mechanism and an answer is held for a session that is open in the Code tab and idle
- **THEN** the session receives the answer in under 5 s without you sending a message

#### Scenario: Reliability bar for choosing a mechanism
- **WHEN** a candidate mechanism is tried 20 times in a row against an idle open Code-tab session
- **THEN** it qualifies only if every one of the 20 deliveries arrives in under 5 s

### Requirement: Honest Fallback When the Decision Names the Fallback
If decision record 0001 names the fallback, agent-office SHALL hold the answer until your next message or the session's next turn, and the page SHALL say that the answer is waiting for that.

#### Scenario: Decision names the fallback
- **WHEN** decision record 0001 names the fallback and an answer is held for an idle open session
- **THEN** the answer stays held and is delivered on your next message or the next turn
- **AND** the page tells you the answer is waiting for that

### Requirement: Waking Never Takes or Loses an Answer
A wake mechanism SHALL NOT mark an answer taken before the agent has actually read it, and SHALL NOT compete with the hooks for the same answer. An answer whose session closes before the wake SHALL remain held.

#### Scenario: Session closes before the wake
- **WHEN** a background wait or other wake is pending and the session closes first
- **THEN** the answer is still held afterwards

#### Scenario: Wake and hooks do not both take an answer
- **WHEN** the wake fires while a hook is also delivering held answers
- **THEN** each answer is taken exactly once

### Requirement: Session Identity From Claude Code
agent-office SHALL identify the asking session by Claude Code's own `CLAUDE_CODE_SESSION_ID`, available to hooks and to Bash, without an add-on. M0 records whether the id stays the same across `--resume`, `/clear` and compaction, and M3 follows that record.

#### Scenario: Hooks and Bash see the session id
- **WHEN** a hook or a Bash command runs in a Code-tab or terminal session
- **THEN** `CLAUDE_CODE_SESSION_ID` is set and names that session

### Requirement: Hook Delivery Points Follow the Decision Record
For each place (the desktop app's Code tab, the terminal CLI) where decision record 0001 shows a hook (SessionStart, PostToolUse, Stop, UserPromptSubmit) fires and its injected `additionalContext` reaches the model, agent-office SHALL deliver held answers through that hook there. If the record shows a hook does not, agent-office SHALL NOT rely on that hook in that place.

#### Scenario: Hook recorded as working
- **WHEN** decision record 0001 shows a hook fires and its `additionalContext` reaches the model in the Code tab or the terminal
- **THEN** held answers are delivered through that hook in that place, and the model sees them

#### Scenario: Hook recorded as not working
- **WHEN** decision record 0001 shows a hook does not fire, or its injected text does not reach the model, in a place
- **THEN** agent-office does not depend on that hook to deliver answers in that place
