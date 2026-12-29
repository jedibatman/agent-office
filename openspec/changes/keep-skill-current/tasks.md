## 1. Skill Version (T1)

- [x] 1.1 `plugin.rs`: stamp the version when the plugin is written, and read it back from an installed copy; tests `plugin_write_stamps_the_skill_version`, and the whole-copy test updated
- [x] 1.2 `SKILL.md`: the version line and the rule to load a newer one; test `skill_says_to_load_a_newer_version` in `plugin_files.rs`

## 2. Hook Line (T1)

- [x] 2.1 `delivery.rs` and `hook.rs`: the skill line in deliveries, within the limit; tests `delivery_names_the_installed_skill`, `skill_line_counts_toward_the_limit` and `hooks_leave_out_an_unknown_skill_version` in `hooks.rs`
- [x] 2.2 `hook.rs`: the skill line at SessionStart, alone in a run or with nobody attending; test `session_start_names_the_installed_skill`

## 3. Rewriting Rule (T1)

- [x] 3.1 `SKILL.md`: the wider test, Closed means done, and the background task exception; reviews before publishing, and no "working" status on a waiting page; tests `skill_says_when_to_rewrite_a_page`, `skill_leaves_no_page_locked`, `skill_keeps_reviews_before_publishing` and `skill_never_says_working_on_a_waiting_page`

## 4. Docs

- [x] 4.1 Guide, concepts, flows, the agent-host contract, the Claude Code binding page and operations
- [ ] 4.2 Roadmap row and decision index

## 5. Acceptance

- [x] 5.1 Workspace tests, clippy and format pass; `openspec validate --all --strict` and `sh scripts/docs/check-links.sh` pass
- [x] 5.2 On a throwaway home with a stamped plugin, a real hook run shows the line; and a Claude Code process older than an install gets the new text when it loads the skill again
