# claude-code-plugin Delta

## MODIFIED Requirements

### Requirement: Skill Covers Links and Page Replies
The skill SHALL say: `publish` prints `{"id", "version", "took_over_from", "changed_type_from", "url"}`; publish the same id again for the next round; give the owner the `url` that `publish` prints every time; never run `agent-office open` unless the owner asks, so nothing an agent does moves the owner's screen; show that you heard with `status`, then put the outcome in `result` and set `closed`.

#### Scenario: Links and replies (`skill_covers_links_and_page_replies`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `"took_over_from", "changed_type_from", "url"`, `next round`, `` the `url` that `publish` prints ``, `unless the owner asks`, `moves the owner's screen` and `` set `closed` ``

## ADDED Requirements

### Requirement: Skill Covers Changing a Page's Type
The skill SHALL say: a next round that needs another kind of page keeps its id and is published with the new `--type`, never under a new id with a note that it moved; checks and work pages can't change, and only the owning session can change a type; the owner's link, comments and earlier answers stay, while live state starts empty and unsent picks go, so change type only when the kind of answer changes; and an unexpected `changed_type_from` means an id was reused by mistake.

#### Scenario: Skill text (`skill_covers_changing_a_pages_type`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `another kind of page`, `Never leave a page that says it moved`, `Checks and work pages can't change type`, `unsent picks` and `changed_type_from`
