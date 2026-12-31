## ADDED Requirements

### Requirement: Show Stays Within What Codex Shows
When the session variables of a host that cuts long command output are set, `show` SHALL print the page only if it fits that host's limit for `take`, or if stdout is a regular file. Otherwise it SHALL print nothing and exit 3 with `page_too_long` and a detail that gives the command writing to a file. Codex is such a host; Claude Code is not.

#### Scenario: A long page (`show_in_codex_sends_a_long_page_to_a_file`)
- **WHEN** a page of 30,000 bytes is shown with Codex's session variable set, to a pipe and then to a file, and with only Claude Code's set, to a pipe
- **THEN** the first prints nothing and exits 3 with `page_too_long`, and the other two print it whole

### Requirement: Codex Section Covers Show
The skill's Codex section SHALL say to send `show` to a file and read it in parts, and that `show` takes no `--host`.

#### Scenario: The section's line (`codex_skill_section_covers_show`)
- **WHEN** a test reads the section
- **THEN** it holds `agent-office show`, writes it to a file, and doesn't list it among the commands that need `--host`
