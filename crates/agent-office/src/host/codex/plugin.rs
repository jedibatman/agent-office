//! Codex's plugins, carried inside the binary.

use std::io;

use crate::host::skill;

/// Codex's text for each marked part of the skill's source.
pub const PARTS: &str = include_str!("../../../../../codex/skill-parts.md");

/// The skill this build gives Codex, still `unstamped`: the source with
/// Codex's parts in place.
pub fn skill_text() -> io::Result<String> {
    skill::build(skill::source()?, Some(PARTS))
}
