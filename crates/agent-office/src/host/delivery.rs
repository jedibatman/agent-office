//! The text that delivers claimed answers to a session, as hook context or
//! as a reopened run's input. Each agent host brings its own limit and names
//! its own `take`.

use ao_core::Claimed;
use ao_core::model::AnswerId;

use crate::cli::take::answer_line;

/// The most answers one hook claims.
pub const MAX_ANSWERS: usize = 8;

/// The longest text an agent host shows whole, in the unit it counts.
pub struct Limit {
    pub max: usize,
    /// A text's length in that unit.
    pub measure: fn(&str) -> usize,
}

/// The delivery text for `claimed`, and the answers it shows, in claim
/// order. It fits `limit`: a first line with the count, `skill` (the skill
/// line) if given, one JSON line per answer (as `take` prints it), `tail` if
/// given, and a last line saying more are held when any answer is left out
/// or the claim was `full` (more may be waiting). That line names `take`,
/// the host's command for the rest, and by id each answer whose line doesn't
/// fit even alone.
pub fn delivery_text(
    claimed: &[Claimed],
    full: bool,
    skill: Option<&str>,
    tail: Option<&str>,
    limit: &Limit,
    take: &str,
) -> (String, Vec<AnswerId>) {
    let units = limit.measure;
    // An answer that can't be printed is left out, so it is released.
    let lines: Vec<(AnswerId, String)> = claimed
        .iter()
        .filter_map(|c| Some((c.id, answer_line(c)?)))
        .collect();
    let (fitting, oversized): (Vec<_>, Vec<_>) = lines.iter().partition(|(_, line)| {
        let extra: usize = [skill, tail].iter().flatten().map(|t| 1 + units(t)).sum();
        units(&first_line(1)) + 1 + units(line) + extra <= limit.max
    });
    let overflow_line = format!("More answers are held: run {take}.");
    let overflow = |left_out: bool| -> Option<String> {
        if oversized.is_empty() && !left_out && !full {
            return None;
        }
        let mut line = overflow_line.clone();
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
        if units(&text) <= limit.max {
            return (text, fitting[..k].iter().map(|(id, _)| *id).collect());
        }
    }
    // Unreachable in practice: the overflow line alone always fits.
    (overflow_line, Vec::new())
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

fn first_line(n: usize) -> String {
    format!("agent-office: {n} answer(s) arrived. Each is separate; act on each id once.")
}

#[cfg(test)]
mod tests {
    use ao_core::model::{AnswerKind, ClaimToken, PageId};
    use serde_json::json;

    use super::*;

    const TAKE: &str = "agent-office take --host other";

    /// Held messages with these texts, claimed.
    fn claimed(texts: &[&str]) -> Vec<Claimed> {
        let message = |text: &&str| Claimed {
            id: AnswerId(ulid::Ulid::generate()),
            token: ClaimToken("t".into()),
            page: PageId("p1".into()),
            version: 1,
            kind: AnswerKind::Message,
            data: json!({"text": text}),
            anchor: None,
            made_ms: 1,
            made_by_person: true,
        };
        texts.iter().map(message).collect()
    }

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

    /// The euro sign is one UTF-16 unit and three bytes, so a byte limit of
    /// the same number holds fewer of the same answers.
    #[test]
    fn limit_measures_as_told() {
        let wide = "\u{20ac}".repeat(1_000);
        let answers = claimed(&[wide.as_str(); 4]);
        let units: fn(&str) -> usize = |text| text.encode_utf16().count();
        let bytes: fn(&str) -> usize = str::len;
        for (measure, shown) in [(units, 4), (bytes, 1)] {
            let limit = Limit {
                max: 6_000,
                measure,
            };
            let (text, included) = delivery_text(&answers, false, None, None, &limit, TAKE);
            assert!(measure(&text) <= limit.max, "{}", measure(&text));
            let ids: Vec<_> = answers[..shown].iter().map(|c| c.id).collect();
            assert_eq!(included, ids);
            assert_eq!(text.contains("More answers are held"), shown < 4, "{text}");
        }
    }

    #[test]
    fn overflow_line_names_the_hosts_take() {
        let limit = Limit {
            max: 500,
            measure: str::len,
        };
        let last = |answers: &[Claimed], full: bool| {
            let (text, _) = delivery_text(answers, full, None, None, &limit, TAKE);
            text.lines().last().unwrap().to_owned()
        };
        let line = "More answers are held: run agent-office take --host other.";
        assert_eq!(last(&claimed(&["short"]), true), line);
        let long = claimed(&[&"x".repeat(600)]);
        let id = long[0].id;
        assert_eq!(
            last(&long, false),
            format!("{line} Too long to show here: {id}.")
        );
    }
}
