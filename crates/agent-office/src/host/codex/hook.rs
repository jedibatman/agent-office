//! What is Codex's own in `agent-office hook --host codex <event>`: where the
//! session comes from, the limits and the text of a session's start.

use crate::host::hooks::Limit;

/// The longest delivery text as additional context, in bytes: 2.4 for each
/// of the 5,000 tokens the hooks plugin asks for, so dense text fits too.
/// Codex cuts a longer one, and its answers would already count as taken.
pub const CONTEXT: Limit = Limit {
    max: 12_000,
    measure: str::len,
};
/// The command that takes the answers a delivery left out.
pub const TAKE: &str = "agent-office take --host codex";
