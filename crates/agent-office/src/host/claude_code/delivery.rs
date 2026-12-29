//! The text that delivers claimed answers to a Claude Code session, as
//! hook context or as a reopened run's input.

use ao_core::Claimed;
use ao_core::model::AnswerId;

use crate::cli::take::answer_line;

/// The longest delivery text, in UTF-16 code units (the length Claude
/// Code's 10,000 cap counts).
pub const MAX_TEXT_UNITS: usize = 9_000;
/// The most answers one hook claims.
pub const MAX_ANSWERS: usize = 8;

const OVERFLOW_LINE: &str = "More answers are held: run agent-office take.";

/// The delivery text for `claimed`, and the answers it shows, in claim
/// order. It is at most `MAX_TEXT_UNITS` UTF-16 units: a first line with
/// the count, `skill` (the skill line) if given, one JSON line per answer
/// (as `take` prints it), `tail` if given, and a last line saying more are held when any answer is left
/// out or the claim was `full` (more may be waiting). An answer whose line
/// doesn't fit even alone is named by id on that last line.
pub fn delivery_text(
    claimed: &[Claimed],
    full: bool,
    skill: Option<&str>,
    tail: Option<&str>,
) -> (String, Vec<AnswerId>) {
    // An answer that can't be printed is left out, so it is released.
    let lines: Vec<(AnswerId, String)> = claimed
        .iter()
        .filter_map(|c| Some((c.id, answer_line(c)?)))
        .collect();
    let (fitting, oversized): (Vec<_>, Vec<_>) = lines.iter().partition(|(_, line)| {
        let extra: usize = [skill, tail].iter().flatten().map(|t| 1 + units(t)).sum();
        units(&first_line(1)) + 1 + units(line) + extra <= MAX_TEXT_UNITS
    });
    let overflow = |left_out: bool| -> Option<String> {
        if oversized.is_empty() && !left_out && !full {
            return None;
        }
        let mut line = OVERFLOW_LINE.to_owned();
        if !oversized.is_empty() {
            let ids: Vec<String> = oversized.iter().map(|(id, _)| id.to_string()).collect();
            line.push_str(&format!(" Too long to show here: {}.", ids.join(", ")));
        }
        Some(line)
    };
    for k in (0..=fitting.len()).rev() {
        let mut parts: Vec<String> = Vec::new();
        if k > 0 {
            parts.push(first_line(k));
        }
        parts.extend(skill.map(str::to_owned));
        if k > 0 {
            parts.extend(fitting[..k].iter().map(|(_, line)| line.clone()));
        }
        parts.extend(tail.map(str::to_owned));
        parts.extend(overflow(k < fitting.len()));
        let text = parts.join("\n");
        if units(&text) <= MAX_TEXT_UNITS {
            return (text, fitting[..k].iter().map(|(id, _)| *id).collect());
        }
    }
    // Unreachable in practice: the overflow line alone always fits.
    (OVERFLOW_LINE.to_owned(), Vec::new())
}

/// The line that names the installed skill's version, for an agent whose
/// conversation may hold an older copy. It stands alone, since that copy
/// may say nothing about versions.
pub fn skill_line(version: &str) -> String {
    format!(
        "agent-office skill version: {version}. If the latest agent-office skill text in this \
         conversation gives another version, or none, or was cut short, load the agent-office \
         skill again before you go on, and follow the new text over the old. If you can't, or \
         you already did and its version still differs, carry on."
    )
}

/// A text's length as Claude Code counts it: UTF-16 code units.
fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

fn first_line(n: usize) -> String {
    format!("agent-office: {n} answer(s) arrived. Each is separate; act on each id once.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_line_stands_alone() {
        assert_eq!(
            skill_line("0123abcd"),
            "agent-office skill version: 0123abcd. If the latest agent-office skill text in \
             this conversation gives another version, or none, or was cut short, load the \
             agent-office skill again before you go on, and follow the new text over the \
             old. If you can't, or you already did and its version still differs, carry on."
        );
    }
}
