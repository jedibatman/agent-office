//! The agent host seam: what the service needs from the agent host whose
//! sessions it serves. Core and shared service code reach the host only
//! through this module; the binding for each host lives in a submodule.

pub mod claude_code;

/// What the liveness check found for a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Liveness {
    /// No process holds the session.
    Closed,
    /// A process holds it, or the check couldn't tell.
    Open,
    /// Only a session record of an unknown shape says it is open.
    OpenUnknownRecord,
}
