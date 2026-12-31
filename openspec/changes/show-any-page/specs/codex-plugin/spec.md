## ADDED Requirements

### Requirement: Show Stays Within What Codex Shows
When the session variables of a host that cuts long command output are set, `show` SHALL print the page only if it fits that host's limit for `take`, or if stdout is a regular file. Otherwise it SHALL print nothing and exit 3 with `page_too_long` and a detail that gives the command writing to a file. Codex is such a host; Claude Code is not.

#### Scenario: A long page (`show_in_codex_sends_a_long_page_to_a_file`)
- **WHEN** a page of 30,000 bytes is shown with Codex's session variable set, to a pipe and then to a file, and with only Claude Code's set, to a pipe
- **THEN** the first prints nothing and exits 3 with `page_too_long`, and the other two print it whole

### Requirement: Codex Skill Covers Show
Codex's skill SHALL hold the section on picking up another session's page, and SHALL say to send `show` to a file and read it in parts.

#### Scenario: Both are there (`codex_skill_sends_show_to_a_file`)
- **WHEN** a test reads Codex's built skill
- **THEN** it has the section `Pick Up Another Session's Page`, and an `agent-office show` with its output sent to a file and no `--host` on that line
