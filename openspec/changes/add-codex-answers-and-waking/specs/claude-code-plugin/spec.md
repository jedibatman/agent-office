## ADDED Requirements

### Requirement: A Hook Without a Host Is Claude Code's
`agent-office hook <event>` SHALL be Claude Code's hook, whatever other host's variables are set, so the installed plugin needs no change. `agent-office hook --host claude-code <event>` SHALL do the same.

#### Scenario: Codex's variables present (`claude_hook_ignores_codex_variables`)
- **WHEN** `agent-office hook stop` runs with an answer held for its stdin session and `CODEX_SESSION_ID`, `CODEX_THREAD_ID` and `CODEX_HOME` set
- **THEN** its output is what it is without them, the session's host is `claude-code`, and its `outer_session` is the `CODEX_SESSION_ID`; without them, its signals have no such field

### Requirement: Skill Source Marks the Host's Parts
`plugin/skills/agent-office/SKILL.md` SHALL be Claude Code's whole text, with each part that another host words differently between `<!-- host:<name> -->` and `<!-- /host -->`. Claude Code's skill SHALL be that file without the markers. A marker that is open, nested, repeated or unknown, and a part missing or unused in another host's file, SHALL fail the build of the text. A requirement about what the skill says holds for Claude Code's built text.

#### Scenario: Only the markers go (`claude_code_skill_is_the_source_without_its_markers`)
- **WHEN** a test builds Claude Code's skill
- **THEN** it equals the source with its markers removed, a marker alone on a line together with that line, and holds neither `<!--` nor `codex` in any case

#### Scenario: Markers that don't match (`skill_build_refuses_a_marker_that_does_not_match`)
- **WHEN** a source has an open, a nested or a repeated part, or a host's file lacks a part, has one the source doesn't, or has text outside its parts
- **THEN** each build fails with an error that names the part, or the text outside one

## MODIFIED Requirements

### Requirement: Installed Skill Carries Its Version
`SKILL.md` SHALL hold, before its first section, one line starting ``Skill version: `unstamped` ``. Writing a host's plugin SHALL replace `unstamped` with the first 8 hex digits of the SHA-256 of that host's built text, and change nothing else in it. After that line Claude Code's skill SHALL say to load it again when a hook names another version.

#### Scenario: Stamped (`plugin_write_stamps_the_skill_version`)
- **WHEN** the plugin is written to a home
- **THEN** its `SKILL.md` differs from Claude Code's built text only in the version, which is those 8 digits

#### Scenario: Counted per host (`skill_version_is_counted_per_host`)
- **WHEN** a test builds and stamps both hosts' skills, then does it again with one word changed in Codex's parts
- **THEN** the two versions differ, and only Codex's changes

#### Scenario: In the source (`skill_says_to_load_a_newer_version`)
- **WHEN** a test reads Claude Code's built text
- **THEN** the unstamped line is there once, before the first `## ` heading, with the rule to load the skill again
