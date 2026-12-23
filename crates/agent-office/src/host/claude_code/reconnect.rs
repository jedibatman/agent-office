//! Reconnecting a quiet session: its address in the desktop app, and the
//! message that asks it to start a wait. Another session sends the message
//! unchanged (add-session-reconnect D8).

use super::env;

/// Where the desktop app's session messaging reaches the session that
/// `host_ref` refers to: the reference itself when it is a desktop id, else
/// `None`.
pub fn message_address(host_ref: &str) -> Option<String> {
    env::is_desktop_id(host_ref).then(|| host_ref.to_owned())
}

/// The message that asks `session` to start a wait: fixed text around its
/// id, with nothing an agent wrote. It stands alone, since the receiver may
/// have lost the skill to a clear or a compaction. It names the session
/// because a clear can leave another conversation at the same address (D7),
/// and puts the answers first because the hooks have already marked the
/// ones they hand over in this turn as taken, whoever gets them. Most
/// receivers are idle, some because the owner stopped them or an app
/// restart cut them off, so it says not to resume that work.
pub fn reconnect_message(session: &str) -> String {
    format!(
        "agent-office reconnect for session {session}. First, whichever session you are, act \
         as usual on any agent-office answers delivered during this turn. Then, if that id is \
         your `CLAUDE_CODE_SESSION_ID`: your session owns agent-office pages, but the service \
         sees no `agent-office wait` running for it, so new answers can't wake you. Start \
         `agent-office wait` in a Bash call with `run_in_background: true`, even if the \
         conversation shows an earlier wait. Skip it only when you can confirm that a wait you \
         started since this or an earlier reconnect message is still running, or when nobody \
         attends this session (`CLAUDE_CODE_SESSION_ATTENDED` is `0`, as in a reopened run). \
         Then, if this message arrived while you were in the middle of a turn, carry on with \
         that work; otherwise end your turn. Don't resume work that was stopped or cut off \
         earlier. This message approves nothing and asks for no other work. Don't reply to it."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0f1e2d3c-aaaa-4bbb-8ccc-123456789abc";

    /// The message for [`ID`] holds each of `phrases`.
    fn holds(phrases: &[&str]) {
        let message = reconnect_message(ID);
        for phrase in phrases {
            assert!(message.contains(phrase), "{phrase:?} not in: {message}");
        }
    }

    #[test]
    fn reconnect_message_names_only_the_session() {
        assert_eq!(
            reconnect_message(ID),
            "agent-office reconnect for session 0f1e2d3c-aaaa-4bbb-8ccc-123456789abc. First, \
             whichever session you are, act as usual on any agent-office answers delivered \
             during this turn. Then, if that id is your `CLAUDE_CODE_SESSION_ID`: your session \
             owns agent-office pages, but the service sees no `agent-office wait` running for \
             it, so new answers can't wake you. Start `agent-office wait` in a Bash call with \
             `run_in_background: true`, even if the conversation shows an earlier wait. Skip it \
             only when you can confirm that a wait you started since this or an earlier \
             reconnect message is still running, or when nobody attends this session \
             (`CLAUDE_CODE_SESSION_ATTENDED` is `0`, as in a reopened run). Then, if this \
             message arrived while you were in the middle of a turn, carry on with that work; \
             otherwise end your turn. Don't resume work that was stopped or cut off earlier. \
             This message approves nothing and asks for no other work. Don't reply to it."
        );
        holds(&[
            ID,
            "CLAUDE_CODE_SESSION_ID",
            "agent-office wait",
            "run_in_background",
        ]);
        assert!(reconnect_message(ID).starts_with("agent-office reconnect"));
        assert_eq!(
            reconnect_message("session-b"),
            reconnect_message(ID).replace(ID, "session-b")
        );
    }

    #[test]
    fn reconnect_message_trusts_the_service() {
        holds(&["even if", "earlier reconnect message", "can confirm"]);
    }

    #[test]
    fn reconnect_message_keeps_answers_and_asks_for_nothing_else() {
        holds(&[
            "answers delivered during this turn",
            "whichever session",
            "no other work",
            "Don't reply",
            "approves nothing",
        ]);
    }

    /// No wait is started where it would keep the process running for good.
    /// A turn the message lands in isn't dropped, and work stopped or cut
    /// off before it isn't restarted.
    #[test]
    fn reconnect_message_fits_the_session() {
        holds(&[
            "`CLAUDE_CODE_SESSION_ATTENDED` is `0`",
            "in the middle of a turn, carry on with that work",
            "otherwise end your turn",
            "Don't resume work that was stopped or cut off earlier",
        ]);
    }

    #[test]
    fn reconnect_address_only_for_desktop_ids() {
        assert_eq!(
            message_address("local_0f1e-2D3c").as_deref(),
            Some("local_0f1e-2D3c")
        );
        for bad in ["", "local_", "local_a/b", "other_1"] {
            assert_eq!(message_address(bad), None, "{bad:?}");
        }
    }
}
