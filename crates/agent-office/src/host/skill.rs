//! One source for every host's skill. The source is the first host's whole
//! text, with each part that another host words differently between
//! `<!-- host:<name> -->` and `<!-- /host -->`. A host with words of its own
//! keeps them in a file of parts with the same names, and its skill is the
//! source with each part swapped.

use std::io;

use include_dir::Dir;
use sha2::{Digest, Sha256};

/// The repo's `plugin/` folder, embedded: one host's plugin, and in it the
/// skill and examples that every host's are made from. `build.rs` reruns the
/// build when it changes.
pub static PLUGIN: Dir<'static> = include_dir::include_dir!("$CARGO_MANIFEST_DIR/../../plugin");

/// The skill inside [`PLUGIN`].
pub const SKILL: &str = "skills/agent-office/SKILL.md";

/// What the skill's version line starts with; the version follows, then a
/// closing backtick.
const VERSION_LINE: &str = "Skill version: `";
/// The version in the repo's copy of the skill.
const UNSTAMPED: &str = "unstamped";

const OPEN: &str = "<!-- host:";
const OPEN_END: &str = " -->";
const CLOSE: &str = "<!-- /host -->";
/// The part that replaces the source's description line. That line is front
/// matter, which can't hold a marker, so only a file of parts names it.
const DESCRIPTION: &str = "description";

/// A stretch of a marked text: a part, or the text between two of them.
struct Piece<'a> {
    /// The part's name; `None` between parts.
    name: Option<&'a str>,
    /// What the part's opening marker holds after its name.
    hash: Option<&'a str>,
    text: &'a str,
}

fn error(what: String) -> io::Error {
    io::Error::other(format!("the skill's parts: {what}"))
}

/// The pieces of `text`, in order. A marker alone on its line goes together
/// with that line, and any other by itself. `Err` on a marker that is open,
/// nested, repeated or of no known form, a comment of any other kind
/// included, since a built skill holds none.
fn pieces(text: &str) -> io::Result<Vec<Piece<'_>>> {
    let mut out: Vec<Piece<'_>> = Vec::new();
    let mut open: Option<(&str, Option<&str>)> = None;
    let mut start = 0;
    while let Some(at) = text[start..].find("<!--").map(|n| start + n) {
        let rest = &text[at..];
        let line = rest.lines().next().unwrap_or_default();
        let unknown = || error(format!("`{line}` is no marker"));
        let (marker, end) = if rest.starts_with(CLOSE) {
            (None, at + CLOSE.len())
        } else {
            let inner = rest.strip_prefix(OPEN).ok_or_else(unknown)?;
            let (inner, _) = inner.split_once(OPEN_END).ok_or_else(unknown)?;
            let (name, hash) = match inner.split_once(' ') {
                Some((name, hash)) => (name, Some(hash)),
                None => (inner, None),
            };
            let named = |b: u8| b.is_ascii_lowercase() || b == b'-';
            if name.is_empty() || !name.bytes().all(named) {
                return Err(unknown());
            }
            let end = at + OPEN.len() + inner.len() + OPEN_END.len();
            (Some((name, hash)), end)
        };
        let piece = Piece {
            name: open.map(|(name, _)| name),
            hash: open.and_then(|(_, hash)| hash),
            text: &text[start..at],
        };
        match (open, marker) {
            (Some((name, _)), Some((inner, _))) => {
                return Err(error(format!("`{inner}` starts inside `{name}`")));
            }
            (None, None) => {
                let before = text[..at].trim_end().lines().next_back();
                let before = before.unwrap_or_default();
                return Err(error(format!(
                    "a part ends that never started, after `{before}`"
                )));
            }
            (None, Some((name, _))) if out.iter().any(|p| p.name == Some(name)) => {
                return Err(error(format!("`{name}` is there twice")));
            }
            _ => out.push(piece),
        }
        open = marker;
        let line_start = at == 0 || text[..at].ends_with('\n');
        start = match text[end..].strip_prefix('\n') {
            Some(_) if line_start => end + 1,
            _ => end,
        };
    }
    if let Some((name, _)) = open {
        return Err(error(format!("`{name}` never ends")));
    }
    out.push(Piece {
        name: None,
        hash: None,
        text: &text[start..],
    });
    Ok(out)
}

/// The skill's source, markers included.
pub fn source() -> io::Result<&'static str> {
    let file = PLUGIN.get_file(SKILL).and_then(|f| f.contents_utf8());
    file.ok_or_else(|| io::Error::other("SKILL.md: not embedded as text"))
}

/// One host's skill, still `unstamped`. Without `parts`: the source without
/// its markers. With `parts`: each marked part, and the description line,
/// replaced by the part of the same name. `Err` on any marker or name that
/// doesn't match up.
pub fn build(source: &str, parts: Option<&str>) -> io::Result<String> {
    let source = marked(source)?;
    let Some(parts) = parts else {
        return Ok(source.iter().map(|piece| piece.text).collect());
    };
    let mut parts = named_parts(parts)?;
    let mut take = |name: &str| {
        let at = parts.iter().position(|(part, _)| *part == name);
        let at = at.ok_or_else(|| error(format!("the host's file has no `{name}`")))?;
        Ok::<_, io::Error>(parts.swap_remove(at).1.text)
    };
    let (before, _, after) = description_line(source[0].text)?;
    let description = take(DESCRIPTION)?;
    if !is_description(description) {
        return Err(error(format!("`{DESCRIPTION}` isn't one description line")));
    }
    let mut built = [before, description, after].concat();
    for piece in &source[1..] {
        built.push_str(match piece.name {
            Some(name) => take(name)?,
            None => piece.text,
        });
    }
    match parts.first() {
        Some((name, _)) => Err(error(format!("the skill has no place for `{name}`"))),
        None => Ok(built),
    }
}

/// The pieces of a skill's source; the first is the text before any part.
fn marked(source: &str) -> io::Result<Vec<Piece<'_>>> {
    let pieces = pieces(source)?;
    for piece in &pieces {
        let name = piece.name.unwrap_or_default();
        if piece.hash.is_some() {
            return Err(error(format!("`{name}` has a hash in the skill itself")));
        }
        if name == DESCRIPTION {
            return Err(error(format!("`{name}` is the description line's name")));
        }
    }
    Ok(pieces)
}

/// The parts of a host's file, by name. Nothing but blank lines may stand
/// between them.
fn named_parts(file: &str) -> io::Result<Vec<(&str, Piece<'_>)>> {
    let mut parts = Vec::new();
    for piece in pieces(file)? {
        match piece.name {
            Some(name) => parts.push((name, piece)),
            None if piece.text.trim().is_empty() => {}
            None => {
                let text = piece.text.trim().lines().next().unwrap_or_default();
                return Err(error(format!("text outside any part: `{text}`")));
            }
        }
    }
    Ok(parts)
}

/// `head`, the text up to the first part, around its one description line.
fn description_line(head: &str) -> io::Result<(&str, &str, &str)> {
    let mut found = None;
    let mut at = 0;
    for line in head.split_inclusive('\n') {
        if is_description(line) && found.replace((at, line)).is_some() {
            return Err(error("the skill has two description lines".to_owned()));
        }
        at += line.len();
    }
    let (at, line) = found.ok_or_else(|| error("the skill has no description line".to_owned()))?;
    Ok((&head[..at], line, &head[at + line.len()..]))
}

/// Whether `text` is a front matter description, whole on one line.
fn is_description(text: &str) -> bool {
    text.starts_with("description: ") && text.find('\n') == Some(text.len() - 1)
}

/// `built` with its version in place of `unstamped`. The version is the
/// start of the SHA-256 of `built`, so it changes only when that host's own
/// text does.
pub fn stamp(built: &str) -> io::Result<String> {
    let line = |version: &str| format!("\n{VERSION_LINE}{version}`");
    let marker = line(UNSTAMPED);
    if built.matches(&marker).count() != 1 {
        return Err(io::Error::other("SKILL.md: no single version line"));
    }
    Ok(built.replace(&marker, &line(&short_hash(built))))
}

/// The version in a stamped skill's version line. `None` when it carries
/// none.
pub fn version(skill: &str) -> Option<&str> {
    let rest = skill.lines().find_map(|l| l.strip_prefix(VERSION_LINE))?;
    let (version, _) = rest.split_once('`')?;
    let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    (version.len() == 8 && version.bytes().all(hex)).then_some(version)
}

/// The first 8 hex digits of the text's SHA-256.
fn short_hash(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest[..4].iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::claude_code;

    #[test]
    fn claude_code_skill_is_the_source_without_its_markers() {
        // Taken out in another way than `build` does it.
        let mut expected = String::new();
        for line in source().unwrap().split_inclusive('\n') {
            let marker = line.starts_with("<!-- ") && line.ends_with(" -->\n");
            if marker && line.matches("<!--").count() == 1 {
                continue;
            }
            let mut rest = line;
            while let Some((before, after)) = rest.split_once("<!-- ") {
                expected.push_str(before);
                rest = after.split_once(" -->").unwrap().1;
            }
            expected.push_str(rest);
        }
        let built = claude_code::plugin::skill_text().unwrap();
        assert!(built == expected, "it differs from the source");
        assert!(!built.contains("<!--"));
        assert!(!built.to_lowercase().contains(crate::host::codex::ID));
    }

    #[test]
    fn skill_version_is_counted_per_host() {
        let version = |parts| {
            let stamped = stamp(&build(source().unwrap(), parts).unwrap()).unwrap();
            super::version(&stamped).unwrap().to_owned()
        };
        let parts = crate::host::codex::plugin::PARTS;
        let edited = parts.replacen("end your turn", "finish your turn", 1);
        assert_ne!(edited, parts);
        let (own, other) = (version(None), version(Some(parts)));
        assert_ne!(own, other);
        assert_ne!(version(Some(&edited)), other);
        // The source's own version takes nothing from the parts.
        let digest = short_hash(&claude_code::plugin::skill_text().unwrap());
        assert_eq!(own, digest);
    }

    /// A source with a part inside a line, one of whole lines, and the
    /// description line.
    const SOURCE: &str = "---\nname: x\ndescription: Old.\n---\n\nA <!-- host:one -->first<!-- /host --> b.\n<!-- host:two -->\nsecond\nlines\n<!-- /host -->\nend\n";

    #[test]
    fn skill_build_swaps_each_part_by_name() {
        assert_eq!(
            build(SOURCE, None).unwrap(),
            "---\nname: x\ndescription: Old.\n---\n\nA first b.\nsecond\nlines\nend\n"
        );
        let parts = "<!-- host:description 0 -->\ndescription: New.\n<!-- /host -->\n\n\
            <!-- host:two 0 -->\nother\n<!-- /host -->\n\n<!-- host:one 0 --><!-- /host -->\n";
        assert_eq!(
            build(SOURCE, Some(parts)).unwrap(),
            "---\nname: x\ndescription: New.\n---\n\nA  b.\nother\nend\n",
            "in any order, and a part can be empty"
        );
    }

    #[test]
    fn skill_build_refuses_a_marker_that_does_not_match() {
        let refused = |source: &str, parts: Option<&str>, names: &str| {
            let err = build(source, parts).unwrap_err().to_string();
            assert!(err.contains(names), "{err}\n{source}\n{parts:?}");
        };
        for (source, names) in [
            ("a <!-- host:one -->b", "one"),
            (
                "<!-- host:one -->a<!-- host:two -->b<!-- /host --><!-- /host -->",
                "two",
            ),
            (
                "<!-- host:one -->a<!-- /host --><!-- host:one -->b<!-- /host -->",
                "one",
            ),
            ("words <!-- /host -->", "words"),
            ("a <!-- host:One -->b<!-- /host -->", "host:One"),
            ("a <!-- hots:one -->b<!-- /host -->", "hots:one"),
            ("a <!-- host:one-->b<!-- /host -->", "host:one-->"),
            ("a <!-- host: -->b<!-- /host -->", "host: "),
            ("a <!--/host-->", "<!--/host-->"),
            // A hash belongs in a file of parts alone.
            ("a <!-- host:one 01234567 -->b<!-- /host -->", "one"),
            ("a <!-- host:description -->b<!-- /host -->", "description"),
        ] {
            refused(source, None, names);
        }

        let part = |name: &str, text: &str| format!("<!-- host:{name} 0 -->{text}<!-- /host -->\n");
        let description = "<!-- host:description 0 -->\ndescription: New.\n<!-- /host -->\n";
        let (one, two) = (part("one", "1"), part("two", "2"));
        assert!(build(SOURCE, Some(&format!("{description}{one}{two}"))).is_ok());
        for (parts, names) in [
            (format!("{description}{one}"), "two"),
            (format!("{one}{two}"), "description"),
            (
                format!("{description}{one}{two}{}", part("three", "3")),
                "three",
            ),
            (format!("{description}{one}{two}{one}"), "one"),
            (
                format!("{description}{one}stray words\n{two}"),
                "stray words",
            ),
            (format!("{description}{one}<!-- host:two 0 -->2"), "two"),
            (
                format!("{}{one}{two}", part("description", "New.")),
                "description",
            ),
            (
                format!(
                    "<!-- host:description 0 -->\ndescription: New.\nmore: 1\n<!-- /host -->\n{one}{two}"
                ),
                "description",
            ),
        ] {
            refused(SOURCE, Some(&parts), names);
        }
        // The source must have one description line for the part to replace.
        let parts = format!("{description}{one}{two}");
        refused(
            &SOURCE.replace("description: Old.\n", ""),
            Some(&parts),
            "description",
        );
    }
}
