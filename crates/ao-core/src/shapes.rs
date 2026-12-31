//! Per-type page shapes and answer payloads, adapted from the owner's
//! it-pages patterns, and the checks every page write and answer submit goes
//! through.
//!
//! Version data and live state have separate shapes. Every check refuses
//! with `TooLarge{what}` for a limit or `InvalidData{path}` for a shape
//! error; the path names the offending field, never its value.
//!
//! Field names inside page data and state follow it-pages (camelCase).
//! Defaults are applied here, in the typed shape, and never written back
//! into the stored JSON.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use serde::Deserialize;
use serde::de::value::MapAccessDeserializer;
use serde::de::{self, DeserializeOwned, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

use crate::assets::AssetId;
use crate::comment_items::{CodeAt, CommentItem, check_item};
use crate::error::Error;
use crate::model::{AnswerKind, PageType};

/// Largest page data or page state, as compact JSON text.
pub const MAX_BYTES: usize = 512 * 1024;
/// Deepest nesting of arrays and objects; scalars add no level.
pub const MAX_DEPTH: usize = 32;
/// Most JSON values (containers and scalars) in one document.
pub const MAX_NODES: usize = 20_000;
/// Longest page title, in characters.
pub const MAX_TITLE_CHARS: usize = 200;

const LINK_SCHEMES: [&str; 3] = ["http", "https", "mailto"];

// ---------------------------------------------------------------------------
// Strict deserializing

/// Serde's derived structs also accept a JSON array, taking fields by
/// position. Page shapes must be objects, so each struct derives with
/// `remote = "Self"` (keeping the derived code as an inherent `deserialize`)
/// and this impl reaches that code only through a JSON object.
macro_rules! objects_only {
    ($($ty:ident),* $(,)?) => {$(
        impl<'de> Deserialize<'de> for $ty {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct ObjectVisitor;
                impl<'de> Visitor<'de> for ObjectVisitor {
                    type Value = $ty;
                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str("an object")
                    }
                    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<$ty, A::Error> {
                        $ty::deserialize(MapAccessDeserializer::new(map))
                    }
                }
                d.deserialize_map(ObjectVisitor)
            }
        }
    )*};
}
pub(crate) use objects_only;

/// A unit enum read only from one of its strings. (Serde's derived enums
/// would also take a one-key object such as `{"pass": null}`.)
macro_rules! string_choice {
    ($name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = String::deserialize(d)?;
                match text.as_str() {
                    $($text => Ok($name::$variant),)+
                    other => Err(de::Error::unknown_variant(other, &[$($text),+])),
                }
            }
        }
    };
}
pub(crate) use string_choice;

// ---------------------------------------------------------------------------
// Limits

/// Checks depth and node count without parsing into a typed shape.
pub fn check_structure(value: &Value) -> Result<(), Error> {
    fn walk(v: &Value, level: usize, nodes: &mut usize) -> Result<(), Error> {
        *nodes += 1;
        if *nodes > MAX_NODES {
            return Err(Error::TooLarge { what: "nodes" });
        }
        match v {
            // A container sits one level below its parent; stop before
            // recursing past the limit so deep input can't exhaust the stack.
            Value::Array(_) | Value::Object(_) if level + 1 > MAX_DEPTH => {
                Err(Error::TooLarge { what: "depth" })
            }
            Value::Array(a) => a.iter().try_for_each(|c| walk(c, level + 1, nodes)),
            Value::Object(m) => m.values().try_for_each(|c| walk(c, level + 1, nodes)),
            _ => Ok(()),
        }
    }
    walk(value, 0, &mut 0)
}

/// Checks the nesting of arrays and objects in raw JSON text, before any
/// parser runs, so deep input gets `TooLarge{what:"depth"}` rather than
/// serde's own recursion error (at 128 levels). Brackets inside strings,
/// escaped quotes included, don't count. Malformed text is left to the
/// parser.
pub fn check_text_depth(text: &[u8], max: usize) -> Result<(), Error> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for &b in text {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'[' | b'{' => {
                depth += 1;
                if depth > max {
                    return Err(Error::TooLarge { what: "depth" });
                }
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

/// Checks depth, node count and size, and returns the compact JSON text to
/// store.
pub fn encode(value: &Value) -> Result<String, Error> {
    encode_within(value, MAX_BYTES)
}

fn encode_within(value: &Value, max_bytes: usize) -> Result<String, Error> {
    check_structure(value)?;
    let text = value.to_string();
    if text.len() > max_bytes {
        return Err(Error::TooLarge { what: "bytes" });
    }
    Ok(text)
}

/// Applies a JSON merge patch (RFC 7396): `null` deletes a key, objects
/// merge, and anything else (arrays included) replaces the target whole.
pub fn merge_patch(target: &mut Value, patch: &Value) {
    let Value::Object(patch) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    let Value::Object(target) = target else {
        unreachable!("target was just made an object")
    };
    for (key, value) in patch {
        if value.is_null() {
            target.remove(key);
        } else {
            merge_patch(target.entry(key.clone()).or_insert(Value::Null), value);
        }
    }
}

// ---------------------------------------------------------------------------
// Version data

/// `{name, url}`: the thing a page is about, or a linked pull request.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct Link {
    pub name: String,
    pub url: String,
}

/// Declares a version-data struct with the common optional fields every
/// type accepts: `summary`, `item`, `expires` and `submitLabel`.
macro_rules! data_shape {
    ($(#[$meta:meta])* $name:ident { $($(#[$fmeta:meta])* $field:ident: $ty:ty,)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Deserialize)]
        #[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
        pub struct $name {
            /// Light Markdown, drawn by the UI and never as HTML.
            pub summary: Option<String>,
            pub item: Option<Link>,
            /// `YYYY-MM-DD`.
            pub expires: Option<String>,
            pub submit_label: Option<String>,
            $($(#[$fmeta])* pub $field: $ty,)*
        }
    };
}

/// One question, as options, plan and draft pages use it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
pub struct Question {
    pub id: String,
    pub title: String,
    pub why: Option<String>,
    #[serde(default)]
    pub optional: bool,
    /// Whether free text is allowed besides the listed options.
    #[serde(default = "yes")]
    pub other: bool,
    pub options: Vec<QuestionOption>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
pub struct QuestionOption {
    pub id: String,
    pub name: String,
    pub summary: Option<String>,
    #[serde(default)]
    pub pros: Vec<String>,
    #[serde(default)]
    pub cons: Vec<String>,
    pub cost: Option<String>,
    #[serde(default)]
    pub recommended: bool,
    /// Light Markdown: why it is recommended. A publish needs it on a
    /// recommended option and takes it on no other
    /// ([`PageData::check_whys`]).
    pub why: Option<String>,
    /// The option's mock-up: 1 to [`MAX_IMAGES`] frames when given.
    pub images: Option<Vec<ImageRef>>,
}

/// One frame: an uploaded image, named by its id, and the text that stands
/// in for it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct ImageRef {
    pub asset: String,
    pub alt: String,
    /// Names the frame among the others; required when there are others.
    pub label: Option<String>,
    /// The frame a card shows, in place of the first. At most one in a list,
    /// and none in an `image` block.
    #[serde(default)]
    pub cover: bool,
}

/// One proposed change on a decisions page.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
pub struct Ask {
    pub id: String,
    pub name: String,
    pub url: Option<String>,
    pub kind: Option<String>,
    pub change: String,
    pub reason: Option<String>,
    /// Light Markdown: what happens if the owner rejects. A yes-or-no ask
    /// has it, and one published before the field doesn't.
    pub if_rejected: Option<String>,
    pub risk: Option<String>,
    /// Left out of a yes-or-no ask. See [`Ask::buttons`].
    #[serde(default, deserialize_with = "present")]
    pub choices: Option<Choices>,
    /// 1 to [`MAX_IMAGES`] frames when given.
    pub images: Option<Vec<ImageRef>>,
}

impl Ask {
    /// The text of each button, which is what a decision's `choice` holds.
    /// An ask with neither `choices` nor `ifRejected` was published before
    /// the latter, when every ask could be deferred
    /// (separate-yes-no-from-choices D9).
    pub fn buttons(&self) -> Vec<&str> {
        match &self.choices {
            Some(Choices::Plain(names)) => names.iter().map(String::as_str).collect(),
            Some(Choices::Named(choices)) => choices.iter().map(|c| c.name.as_str()).collect(),
            None if self.if_rejected.is_some() => vec!["Approve", "Reject"],
            None => vec!["Approve", "Reject", "Defer"],
        }
    }
}

/// An ask's `choices`: all strings or all objects. An empty list is plain.
#[derive(Debug, Clone, PartialEq)]
pub enum Choices {
    Plain(Vec<String>),
    Named(Vec<NamedChoice>),
}

/// One button of an ask, with what happens when it is picked.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct NamedChoice {
    pub name: String,
    /// Light Markdown.
    pub effect: String,
    #[serde(default)]
    pub recommended: bool,
    /// As an option's `why`.
    pub why: Option<String>,
}

/// Read by hand because an untagged enum loses the path of a fault inside
/// a choice.
impl<'de> Deserialize<'de> for Choices {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        enum Choice {
            Plain(String),
            Named(NamedChoice),
        }

        impl<'de> Deserialize<'de> for Choice {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct ChoiceVisitor;
                impl<'de> Visitor<'de> for ChoiceVisitor {
                    type Value = Choice;
                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str("a string or an object")
                    }
                    fn visit_str<E: de::Error>(self, text: &str) -> Result<Choice, E> {
                        Ok(Choice::Plain(text.to_owned()))
                    }
                    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Choice, A::Error> {
                        NamedChoice::deserialize(MapAccessDeserializer::new(map)).map(Choice::Named)
                    }
                }
                d.deserialize_any(ChoiceVisitor)
            }
        }

        struct ChoicesVisitor;
        impl<'de> Visitor<'de> for ChoicesVisitor {
            type Value = Choices;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a list of strings or of objects")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Choices, A::Error> {
                let (mut plain, mut named) = (Vec::new(), Vec::new());
                while let Some(choice) = seq.next_element()? {
                    match choice {
                        Choice::Plain(text) => plain.push(text),
                        Choice::Named(choice) => named.push(choice),
                    }
                }
                match (plain.is_empty(), named.is_empty()) {
                    (_, true) => Ok(Choices::Plain(plain)),
                    (true, false) => Ok(Choices::Named(named)),
                    (false, false) => Err(de::Error::custom("strings and objects mixed")),
                }
            }
        }
        d.deserialize_seq(ChoicesVisitor)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
pub struct Section {
    pub heading: String,
    pub body: String,
    /// Ids of questions on the same page.
    #[serde(default)]
    pub questions: Vec<String>,
}

/// One piece of text to be posted, on a draft page.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
pub struct Draft {
    pub id: String,
    pub target: String,
    pub name: String,
    pub url: Option<String>,
    pub text: String,
    pub limit: Option<u32>,
    pub editable: Option<bool>,
    pub markdown: Option<bool>,
    pub why: Option<String>,
    /// The verdict the agent recommends.
    #[serde(default, deserialize_with = "present")]
    pub recommend: Option<DraftPick>,
}

string_choice!(DraftPick {
    Approve => "approve",
    Skip => "skip",
});

string_choice!(ReportFormat {
    Markdown => "markdown",
    Html => "html",
});

data_shape!(OptionsData {
    questions: Vec<Question>,
    #[serde(default = "yes")]
    allow_note: bool,
});

data_shape!(DecisionsData {
    asks: Vec<Ask>,
    #[serde(default)]
    allow_partial: bool,
    /// The page only confirms facts, so its asks have plain choices.
    #[serde(default)]
    confirm_only: bool,
    note_placeholder: Option<String>,
    empty_text: Option<String>,
});

data_shape!(PlanData {
    sections: Vec<Section>,
    questions: Vec<Question>,
});

data_shape!(DraftData {
    drafts: Vec<Draft>,
    #[serde(default)]
    questions: Vec<Question>,
});

data_shape!(ChecksData {});

data_shape!(WorkData {
    #[serde(default = "default_done_days")]
    done_days: u32,
    #[serde(default = "default_stale_hours")]
    stale_hours: u32,
});

data_shape!(ReportData {
    format: ReportFormat,
    body: String,
});

objects_only!(
    Link,
    Question,
    QuestionOption,
    ImageRef,
    Ask,
    NamedChoice,
    Section,
    Draft,
    OptionsData,
    DecisionsData,
    PlanData,
    DraftData,
    ChecksData,
    WorkData,
    ReportData,
);

/// Version data parsed into its type's shape, with defaults applied.
#[derive(Debug, Clone, PartialEq)]
pub enum PageData {
    Options(OptionsData),
    Decisions(DecisionsData),
    Plan(PlanData),
    Draft(DraftData),
    Checks(ChecksData),
    Work(WorkData),
    Report(ReportData),
    Blocks(BlocksPage),
}

/// Parses and checks version data for `page_type`. Depth and node count are
/// checked first; size is checked by [`encode`].
pub fn parse_data(page_type: PageType, value: &Value) -> Result<PageData, Error> {
    check_structure(value)?;
    let data = match page_type {
        PageType::Options => PageData::Options(typed(value, "data", &[])?),
        PageType::Decisions => PageData::Decisions(typed(value, "data", &[])?),
        PageType::Plan => PageData::Plan(typed(value, "data", &[])?),
        PageType::Draft => PageData::Draft(typed(value, "data", &[])?),
        PageType::Checks => PageData::Checks(typed(value, "data", &[])?),
        PageType::Work => PageData::Work(typed(value, "data", &[])?),
        PageType::Report => PageData::Report(typed(value, "data", &[])?),
        PageType::Blocks => {
            let data: BlocksData = typed(value, "data", &[])?;
            let blocks = parse_blocks(&data.blocks, "blocks")?;
            PageData::Blocks(BlocksPage { data, blocks })
        }
    };
    data.check()?;
    Ok(data)
}

impl PageData {
    fn check(&self) -> Result<(), Error> {
        let (item, expires) = match self {
            PageData::Options(d) => {
                check_questions("questions", &d.questions)?;
                (&d.item, &d.expires)
            }
            PageData::Decisions(d) => {
                unique_ids("asks", d.asks.iter().map(|a| a.id.as_str()))?;
                for (i, ask) in d.asks.iter().enumerate() {
                    check_opt_url(|| format!("asks[{i}].url"), &ask.url)?;
                    check_opt_images(&format!("asks[{i}]"), &ask.images)?;
                }
                (&d.item, &d.expires)
            }
            PageData::Plan(d) => {
                check_questions("questions", &d.questions)?;
                let known: HashSet<&str> = d.questions.iter().map(|q| q.id.as_str()).collect();
                for (i, section) in d.sections.iter().enumerate() {
                    for (j, q) in section.questions.iter().enumerate() {
                        if !known.contains(q.as_str()) {
                            return Err(invalid(format!("sections[{i}].questions[{j}]")));
                        }
                    }
                }
                (&d.item, &d.expires)
            }
            PageData::Draft(d) => {
                unique_ids("drafts", d.drafts.iter().map(|x| x.id.as_str()))?;
                for (i, draft) in d.drafts.iter().enumerate() {
                    check_opt_url(|| format!("drafts[{i}].url"), &draft.url)?;
                }
                check_questions("questions", &d.questions)?;
                (&d.item, &d.expires)
            }
            PageData::Checks(d) => (&d.item, &d.expires),
            PageData::Work(d) => (&d.item, &d.expires),
            PageData::Report(d) => {
                if d.format == ReportFormat::Markdown {
                    check_chart_blocks(&d.body)?;
                }
                (&d.item, &d.expires)
            }
            PageData::Blocks(page) => {
                check_blocks(&page.blocks)?;
                (&page.data.item, &page.data.expires)
            }
        };
        if let Some(item) = item {
            check_url("item.url".into(), &item.url)?;
        }
        if let Some(expires) = expires
            && !is_date(expires)
        {
            return Err(invalid("expires".into()));
        }
        Ok(())
    }

    /// Checks that each ask and draft says what its buttons do and which one
    /// the agent recommends. For a publish only, as [`PageData::check_whys`]
    /// is (separate-yes-no-from-choices D8).
    pub(crate) fn check_buttons(&self) -> Result<(), Error> {
        match self {
            PageData::Decisions(d) => d.asks.iter().enumerate().try_for_each(|(i, ask)| {
                let at = format!("asks[{i}]");
                if d.confirm_only {
                    check_confirming_ask(&at, ask)
                } else {
                    check_ask(&at, ask)
                }
            }),
            PageData::Draft(d) => d.drafts.iter().enumerate().try_for_each(|(i, draft)| {
                let at = format!("drafts[{i}]");
                match draft.recommend {
                    None if d.drafts.len() > 1 => Err(unclear(format!("{at}.recommend"))),
                    Some(_) if !is_opt_text(draft.why.as_deref()) => {
                        Err(unclear(format!("{at}.why")))
                    }
                    _ => Ok(()),
                }
            }),
            PageData::Options(_)
            | PageData::Plan(_)
            | PageData::Checks(_)
            | PageData::Work(_)
            | PageData::Report(_)
            | PageData::Blocks(_) => Ok(()),
        }
    }

    /// Checks that every recommended option or named choice says why, and no
    /// other does. For a publish only: a version stored before this rule has
    /// none, and is still answered and commented on
    /// (require-recommendation-reasons D3).
    pub(crate) fn check_whys(&self) -> Result<(), Error> {
        match self {
            PageData::Options(OptionsData { questions, .. })
            | PageData::Plan(PlanData { questions, .. })
            | PageData::Draft(DraftData { questions, .. }) => questions
                .iter()
                .enumerate()
                .try_for_each(|(i, q)| option_whys(&format!("questions[{i}]"), &q.options)),
            PageData::Blocks(page) => block_whys("blocks", &page.blocks),
            PageData::Decisions(d) => {
                for (i, ask) in d.asks.iter().enumerate() {
                    let Some(Choices::Named(choices)) = &ask.choices else {
                        continue;
                    };
                    for (k, c) in choices.iter().enumerate() {
                        check_why(c.recommended, c.why.as_deref(), || {
                            format!("asks[{i}].choices[{k}].why")
                        })?;
                    }
                }
                Ok(())
            }
            PageData::Checks(_) | PageData::Work(_) | PageData::Report(_) => Ok(()),
        }
    }

    /// Every image the page names, with the path of its `asset` field, in
    /// reading order. One named twice is listed twice.
    pub fn asset_refs(&self) -> Vec<(String, &str)> {
        let mut refs = Vec::new();
        match self {
            PageData::Options(OptionsData { questions, .. })
            | PageData::Plan(PlanData { questions, .. })
            | PageData::Draft(DraftData { questions, .. }) => {
                for (i, q) in questions.iter().enumerate() {
                    option_refs(&format!("questions[{i}]"), &q.options, &mut refs);
                }
            }
            PageData::Decisions(d) => {
                for (i, ask) in d.asks.iter().enumerate() {
                    image_refs(
                        &format!("asks[{i}]"),
                        ask.images.iter().flatten(),
                        &mut refs,
                    );
                }
            }
            PageData::Blocks(page) => block_refs("blocks", &page.blocks, &mut refs),
            PageData::Checks(_) | PageData::Work(_) | PageData::Report(_) => {}
        }
        refs
    }
}

// ---------------------------------------------------------------------------
// Reasons for recommendations

fn check_why(
    recommended: bool,
    why: Option<&str>,
    path: impl FnOnce() -> String,
) -> Result<(), Error> {
    match (recommended, why) {
        (true, Some(why)) if is_display_text(why) => Ok(()),
        (true, _) => Err(Error::MissingWhy { path: path() }),
        (false, Some(_)) => Err(Error::StrayWhy { path: path() }),
        (false, None) => Ok(()),
    }
}

fn option_whys(at: &str, options: &[QuestionOption]) -> Result<(), Error> {
    options.iter().enumerate().try_for_each(|(k, option)| {
        check_why(option.recommended, option.why.as_deref(), || {
            format!("{at}.options[{k}].why")
        })
    })
}

fn block_whys(path: &str, blocks: &[Block]) -> Result<(), Error> {
    for (i, block) in blocks.iter().enumerate() {
        let at = format!("{path}[{i}]");
        match block {
            Block::Group(g) => block_whys(&format!("{at}.blocks"), &g.blocks)?,
            Block::Choice(c) => option_whys(&at, &c.options)?,
            Block::Multi(m) => option_whys(&at, &m.options)?,
            Block::Text(_)
            | Block::Callout(_)
            | Block::Table(_)
            | Block::Code(_)
            | Block::Diff(_)
            | Block::Image(_)
            | Block::Field(_)
            | Block::Number(_)
            | Block::Date(_)
            | Block::Toggle(_)
            | Block::Rows(_) => {}
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// What an ask's buttons do

/// How many named choices an ask has.
const NAMED_CHOICES: std::ops::RangeInclusive<usize> = 2..=4;
/// Longest name of a choice, in code points.
const MAX_CHOICE_NAME_CHARS: usize = 80;

fn unclear(path: String) -> Error {
    Error::UnclearChoice { path }
}

/// Turns a shape error in an ask's `choices` or a draft's `recommend` into
/// the refusal that explains them: an agent whose skill is older than the
/// fields meets it first (separate-yes-no-from-choices D11). So does one that
/// puts an option's `recommended`, or the page's `confirmOnly`, on the item.
pub(crate) fn unclear_if_on_buttons(e: Error) -> Error {
    let on_buttons = |path: &str| {
        let within = |list: &str, field: &str| {
            path.strip_prefix(list)
                .and_then(|rest| rest.split_once("].")?.1.strip_prefix(field))
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
        };
        ["choices", "recommended", "confirmOnly"]
            .iter()
            .any(|field| within("asks[", field))
            || ["recommend", "recommended"]
                .iter()
                .any(|field| within("drafts[", field))
    };
    match e {
        Error::InvalidData { path } if on_buttons(&path) => unclear(path),
        e => e,
    }
}

/// The mark an agent might write into a button's own text, folded.
const MARK_IN_NAME: &str = "(recommended)";

/// `text` as two buttons are told apart, and names are looked up: without
/// its case, and with its white space as a page draws it.
fn folded(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// A yes-or-no ask gives both its reasons; any other has named choices.
fn check_ask(at: &str, ask: &Ask) -> Result<(), Error> {
    let field = |name: &str| unclear(format!("{at}.{name}"));
    let choices = match &ask.choices {
        None if !is_opt_text(ask.reason.as_deref()) => return Err(field("reason")),
        None if !is_opt_text(ask.if_rejected.as_deref()) => return Err(field("ifRejected")),
        None => return Ok(()),
        Some(Choices::Plain(_)) => return Err(field("choices")),
        Some(Choices::Named(choices)) => choices,
    };
    if !NAMED_CHOICES.contains(&choices.len()) {
        return Err(field("choices"));
    }
    if ask.reason.is_some() {
        return Err(field("reason"));
    }
    if ask.if_rejected.is_some() {
        return Err(field("ifRejected"));
    }
    let (mut names, mut effects) = (HashSet::new(), HashSet::new());
    let mut picked = false;
    for (k, choice) in choices.iter().enumerate() {
        let field = |name: &str| unclear(format!("{at}.choices[{k}].{name}"));
        let name = folded(&choice.name);
        // A name says what its button does, and the mark is `recommended`.
        let says_nothing = matches!(
            name.as_str(),
            "" | "approve" | "reject" | "defer" | "yes" | "no"
        );
        if says_nothing
            || name.ends_with(MARK_IN_NAME)
            || !chars_within(&choice.name, 1, MAX_CHOICE_NAME_CHARS)
            || !names.insert(name)
        {
            return Err(field("name"));
        }
        if !is_display_text(&choice.effect) || !effects.insert(folded(&choice.effect)) {
            return Err(field("effect"));
        }
        if choice.recommended && std::mem::replace(&mut picked, true) {
            return Err(field("recommended"));
        }
    }
    Ok(())
}

/// An ask on a `confirmOnly` page has two or more different plain choices,
/// none of which approves or rejects a change.
fn check_confirming_ask(at: &str, ask: &Ask) -> Result<(), Error> {
    let names = match &ask.choices {
        Some(Choices::Plain(names)) if names.len() >= 2 => names,
        _ => return Err(unclear(format!("{at}.choices"))),
    };
    let mut seen = HashSet::new();
    for (k, name) in names.iter().enumerate() {
        let name = folded(name);
        let refused = matches!(name.as_str(), "" | "approve" | "reject" | "defer")
            || name.ends_with(MARK_IN_NAME);
        if refused || !seen.insert(name) {
            return Err(unclear(format!("{at}.choices[{k}]")));
        }
    }
    if ask.if_rejected.is_some() {
        return Err(unclear(format!("{at}.ifRejected")));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Images

/// Most frames in one `images` list.
pub const MAX_IMAGES: usize = 4;
/// Longest `alt`, in code points.
pub const MAX_ALT_CHARS: usize = 500;
/// Longest frame label, in code points.
pub const MAX_FRAME_LABEL_CHARS: usize = 40;

/// The `images` of an option or an ask at `at`, which may leave it out.
fn check_opt_images(at: &str, images: &Option<Vec<ImageRef>>) -> Result<(), Error> {
    images
        .as_ref()
        .map_or(Ok(()), |images| check_images(at, images))
}

/// The `images` of whatever sits at `at`: 1 to [`MAX_IMAGES`] frames, each
/// with a well-formed id and an `alt`, and, when there are two or more, a
/// label unlike the others'. At most one is the cover. Whether the store
/// holds them is checked at publish.
fn check_images(at: &str, images: &[ImageRef]) -> Result<(), Error> {
    if !(1..=MAX_IMAGES).contains(&images.len()) {
        return Err(invalid(format!("{at}.images")));
    }
    let shown = |text: &str, max: usize| is_display_text(text) && chars_within(text, 1, max);
    let mut labels = HashSet::new();
    let mut covered = false;
    for (i, image) in images.iter().enumerate() {
        let field = |name: &str| invalid(format!("{at}.images[{i}].{name}"));
        if AssetId::parse(&image.asset).is_err() {
            return Err(field("asset"));
        }
        if !shown(&image.alt, MAX_ALT_CHARS) {
            return Err(field("alt"));
        }
        let labelled = match &image.label {
            Some(label) => shown(label, MAX_FRAME_LABEL_CHARS) && labels.insert(label),
            None => images.len() == 1,
        };
        if !labelled {
            return Err(field("label"));
        }
        if image.cover && std::mem::replace(&mut covered, true) {
            return Err(field("cover"));
        }
    }
    Ok(())
}

fn image_refs<'a>(
    at: &str,
    images: impl IntoIterator<Item = &'a ImageRef>,
    out: &mut Vec<(String, &'a str)>,
) {
    for (i, image) in images.into_iter().enumerate() {
        out.push((format!("{at}.images[{i}].asset"), &image.asset));
    }
}

fn option_refs<'a>(at: &str, options: &'a [QuestionOption], out: &mut Vec<(String, &'a str)>) {
    for (i, option) in options.iter().enumerate() {
        let at = format!("{at}.options[{i}]");
        image_refs(&at, option.images.iter().flatten(), out);
    }
}

fn block_refs<'a>(path: &str, blocks: &'a [Block], out: &mut Vec<(String, &'a str)>) {
    for (i, block) in blocks.iter().enumerate() {
        let at = format!("{path}[{i}]");
        match block {
            Block::Image(b) => image_refs(&at, &b.images, out),
            Block::Group(g) => block_refs(&format!("{at}.blocks"), &g.blocks, out),
            Block::Choice(c) => option_refs(&at, &c.options, out),
            Block::Multi(m) => option_refs(&at, &m.options, out),
            Block::Text(_)
            | Block::Callout(_)
            | Block::Table(_)
            | Block::Code(_)
            | Block::Diff(_)
            | Block::Field(_)
            | Block::Number(_)
            | Block::Date(_)
            | Block::Toggle(_)
            | Block::Rows(_) => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Block pages

/// Most blocks on one page, counted across groups.
pub const MAX_BLOCKS: usize = 300;
/// Most inputs on one page, counted across groups.
pub const MAX_INPUTS: usize = 100;
/// Deepest nesting of groups: a group in a group in a group.
pub const MAX_GROUP_DEPTH: usize = 3;
/// Most options on one `choice` or `multi`.
pub const MAX_OPTIONS: usize = 50;
/// Most columns on a `table` or a `rows` input.
pub const MAX_TABLE_COLUMNS: usize = 20;
/// Most rows on a `table`.
pub const MAX_TABLE_ROWS: usize = 500;
/// Most rows on a `rows` input.
pub const MAX_INPUT_ROWS: usize = 200;
/// Most choices a `rows` input offers per row.
pub const MAX_ROW_CHOICES: usize = 8;
/// Longest `field` value, row note or Other text, in code points.
pub const MAX_FIELD_CHARS: usize = 4_000;
/// Longest input label, `code` or `diff` title, or `image` caption, in code
/// points.
pub const MAX_LABEL_CHARS: usize = 200;
/// Largest `code` source or `diff` patch, in bytes as UTF-8 (add-code-blocks D9).
pub const MAX_CODE_BYTES: usize = 256 * 1024;
/// Most lines in a `code` source or `diff` patch: one per line break plus
/// one, not counting a break that ends the text.
pub const MAX_CODE_LINES: usize = 5_000;
/// Longest `code` language, in code points.
pub const MAX_LANGUAGE_CHARS: usize = 40;
/// Longest `number` unit or chart axis unit, in code points.
pub const MAX_UNIT_CHARS: usize = 24;
/// Longest block, option or row id. Ids use `a-z`, `0-9`, `-` and `_`.
pub const MAX_ID_CHARS: usize = 64;
/// How far a number may sit from a step, measured in steps.
pub const STEP_TOLERANCE: f64 = 1e-9;
/// Largest magnitude of any number on a block page.
pub const MAX_NUMBER: f64 = 1e15;

string_choice!(CalloutTone {
    Info => "info",
    Warning => "warning",
    Risk => "risk",
});

string_choice!(NumberControl {
    Box => "box",
    Slider => "slider",
});

/// A table cell: text, a number, or empty (`null`).
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Text(String),
    Number(f64),
    Empty,
}

impl<'de> Deserialize<'de> for Cell {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        match Value::deserialize(d)? {
            Value::String(text) => Ok(Cell::Text(text)),
            Value::Number(n) => n
                .as_f64()
                .map(Cell::Number)
                .ok_or_else(|| de::Error::custom("a number out of range")),
            Value::Null => Ok(Cell::Empty),
            _ => Err(de::Error::custom("a cell is text, a number or null")),
        }
    }
}

/// A value a show-if condition compares against. Numbers are 64-bit floats,
/// so `10` and `10.0` are the same literal.
#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Text(String),
    Number(f64),
    Bool(bool),
}

impl<'de> Deserialize<'de> for Literal {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        match Value::deserialize(d)? {
            Value::String(text) => Ok(Literal::Text(text)),
            Value::Number(n) => n
                .as_f64()
                .map(Literal::Number)
                .ok_or_else(|| de::Error::custom("a number out of range")),
            Value::Bool(b) => Ok(Literal::Bool(b)),
            _ => Err(de::Error::custom(
                "a literal is a string, number or boolean",
            )),
        }
    }
}

/// When a block is shown: one test on one earlier input.
#[derive(Debug, Clone, PartialEq)]
pub struct ShowIf {
    /// The id of an input earlier in reading order.
    pub input: String,
    pub test: ShowIfTest,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ShowIfTest {
    /// `equals`: the value is this literal.
    Equals(Literal),
    /// `in`: the value is one of these literals.
    In(Vec<Literal>),
    /// `includes`: a `multi` value holds this option id.
    Includes(String),
    /// `answered`: whether the input has a value (Other text counts).
    Answered(bool),
}

/// `showIf` as written: the input and exactly one of the tests. A test
/// written as `null` is present, and fails at its own key.
#[derive(Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
struct ShowIfFields {
    input: String,
    #[serde(default, deserialize_with = "present")]
    equals: Option<Literal>,
    #[serde(rename = "in", default, deserialize_with = "present")]
    one_of: Option<Vec<Literal>>,
    #[serde(default, deserialize_with = "present")]
    includes: Option<String>,
    #[serde(default, deserialize_with = "present")]
    answered: Option<bool>,
}

/// A key that is there, `null` included: `null` must parse as `T`, so it
/// is never read as a missing key.
pub(crate) fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

impl<'de> Deserialize<'de> for ShowIf {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let fields = <ShowIfFields as Deserialize>::deserialize(d)?;
        let mut tests = [
            fields.equals.map(ShowIfTest::Equals),
            fields.one_of.map(ShowIfTest::In),
            fields.includes.map(ShowIfTest::Includes),
            fields.answered.map(ShowIfTest::Answered),
        ]
        .into_iter()
        .flatten();
        match (tests.next(), tests.next()) {
            (Some(test), None) => Ok(ShowIf {
                input: fields.input,
                test,
            }),
            _ => Err(de::Error::custom("showIf takes exactly one test")),
        }
    }
}

/// Declares a content block's struct: an optional `id` and `showIf`, then
/// its own fields. Parsed from the block without its `type`.
macro_rules! content_block {
    ($(#[$meta:meta])* $name:ident { $($(#[$fmeta:meta])* $field:ident: $ty:ty,)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Deserialize)]
        #[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
        pub struct $name {
            pub id: Option<String>,
            pub show_if: Option<ShowIf>,
            $($(#[$fmeta])* pub $field: $ty,)*
        }
    };
}

/// Declares an input's struct: `id`, `label`, `help`, `optional` and
/// `showIf`, then its own fields. Parsed from the block without its `type`.
macro_rules! input_block {
    ($(#[$meta:meta])* $name:ident { $($(#[$fmeta:meta])* $field:ident: $ty:ty,)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Deserialize)]
        #[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
        pub struct $name {
            pub id: String,
            pub label: String,
            /// Light Markdown.
            pub help: Option<String>,
            #[serde(default)]
            pub optional: bool,
            pub show_if: Option<ShowIf>,
            $($(#[$fmeta])* pub $field: $ty,)*
        }
    };
}

content_block!(
    /// `text`: light Markdown.
    TextBlock { body: String, }
);

content_block!(
    /// `callout`: light Markdown in one of three tones.
    CalloutBlock {
        tone: CalloutTone,
        body: String,
    }
);

content_block!(
    /// `table`: plain cells under column headings.
    TableBlock {
        columns: Vec<String>,
        rows: Vec<Vec<Cell>>,
        caption: Option<String>,
    }
);

content_block!(
    /// `code`: source in a language the UI may colour; any language is accepted.
    CodeBlock {
        language: String,
        source: String,
        title: Option<String>,
    }
);

content_block!(
    /// `diff`: patch text as `git diff` prints it; the service never parses it.
    DiffBlock {
        patch: String,
        title: Option<String>,
    }
);

content_block!(
    /// `image`: uploaded images, shown one frame at a time.
    ImageBlock {
        images: Vec<ImageRef>,
        caption: Option<String>,
    }
);

/// `group` as written: its `blocks` are walked by hand, like the page's.
#[derive(Deserialize)]
#[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
struct GroupFields {
    id: Option<String>,
    show_if: Option<ShowIf>,
    title: String,
    blocks: Vec<Value>,
    #[serde(default)]
    folded: bool,
}

/// `group`: a titled run of blocks, open unless `folded`.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupBlock {
    pub id: Option<String>,
    pub show_if: Option<ShowIf>,
    pub title: String,
    pub folded: bool,
    pub blocks: Vec<Block>,
}

input_block!(
    /// `choice`: one option, or Other text when `other` is on.
    ChoiceInput {
        options: Vec<QuestionOption>,
        #[serde(default)]
        other: bool,
    }
);

input_block!(
    /// `multi`: `min` to `max` distinct options.
    MultiInput {
        options: Vec<QuestionOption>,
        #[serde(default = "one")]
        min: u32,
        max: Option<u32>,
    }
);

impl MultiInput {
    /// `max`, or the option count when it is left out.
    pub fn max_picks(&self) -> usize {
        self.max.map_or(self.options.len(), |max| max as usize)
    }
}

input_block!(
    /// `field`: free text of 1 to `maxLength` code points.
    FieldInput {
        #[serde(default)]
        multiline: bool,
        #[serde(default = "max_field_chars")]
        max_length: u32,
        placeholder: Option<String>,
    }
);

input_block!(
    /// `number`: within `min` and `max`, and on a `step` from `min` (or 0).
    NumberInput {
        min: Option<f64>,
        max: Option<f64>,
        step: Option<f64>,
        unit: Option<String>,
        #[serde(default = "box_control")]
        control: NumberControl,
        default: Option<f64>,
    }
);

input_block!(
    /// `date`: a calendar date within `min` and `max`.
    DateInput {
        min: Option<String>,
        max: Option<String>,
        default: Option<String>,
    }
);

input_block!(
    /// `toggle`: yes or no.
    ToggleInput { default: Option<bool>, }
);

input_block!(
    /// `rows`: one of `choices` per row, and a note per row when `note` is on.
    RowsInput {
        columns: Vec<String>,
        rows: Vec<InputRow>,
        choices: Vec<String>,
        #[serde(default)]
        note: bool,
    }
);

/// One row of a `rows` input.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct InputRow {
    pub id: String,
    pub cells: Vec<Cell>,
}

objects_only!(
    ShowIfFields,
    TextBlock,
    CalloutBlock,
    TableBlock,
    CodeBlock,
    DiffBlock,
    ImageBlock,
    GroupFields,
    ChoiceInput,
    MultiInput,
    FieldInput,
    NumberInput,
    DateInput,
    ToggleInput,
    RowsInput,
    InputRow,
);

/// One block of a blocks page, parsed by its `type`.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Text(TextBlock),
    Callout(CalloutBlock),
    Table(TableBlock),
    Code(CodeBlock),
    Diff(DiffBlock),
    Image(ImageBlock),
    Group(GroupBlock),
    Choice(ChoiceInput),
    Multi(MultiInput),
    Field(FieldInput),
    Number(NumberInput),
    Date(DateInput),
    Toggle(ToggleInput),
    Rows(RowsInput),
}

impl Block {
    /// The block's `type`, as it is written in the page's data.
    pub fn type_name(&self) -> &'static str {
        match self {
            Block::Text(_) => "text",
            Block::Callout(_) => "callout",
            Block::Table(_) => "table",
            Block::Code(_) => "code",
            Block::Diff(_) => "diff",
            Block::Image(_) => "image",
            Block::Group(_) => "group",
            Block::Choice(_) => "choice",
            Block::Multi(_) => "multi",
            Block::Field(_) => "field",
            Block::Number(_) => "number",
            Block::Date(_) => "date",
            Block::Toggle(_) => "toggle",
            Block::Rows(_) => "rows",
        }
    }

    /// The block's id: always there on an input, optional on content.
    pub fn id(&self) -> Option<&str> {
        match self {
            Block::Text(b) => b.id.as_deref(),
            Block::Callout(b) => b.id.as_deref(),
            Block::Table(b) => b.id.as_deref(),
            Block::Code(b) => b.id.as_deref(),
            Block::Diff(b) => b.id.as_deref(),
            Block::Image(b) => b.id.as_deref(),
            Block::Group(b) => b.id.as_deref(),
            Block::Choice(b) => Some(&b.id),
            Block::Multi(b) => Some(&b.id),
            Block::Field(b) => Some(&b.id),
            Block::Number(b) => Some(&b.id),
            Block::Date(b) => Some(&b.id),
            Block::Toggle(b) => Some(&b.id),
            Block::Rows(b) => Some(&b.id),
        }
    }

    pub fn show_if(&self) -> Option<&ShowIf> {
        match self {
            Block::Text(b) => b.show_if.as_ref(),
            Block::Callout(b) => b.show_if.as_ref(),
            Block::Table(b) => b.show_if.as_ref(),
            Block::Code(b) => b.show_if.as_ref(),
            Block::Diff(b) => b.show_if.as_ref(),
            Block::Image(b) => b.show_if.as_ref(),
            Block::Group(b) => b.show_if.as_ref(),
            Block::Choice(b) => b.show_if.as_ref(),
            Block::Multi(b) => b.show_if.as_ref(),
            Block::Field(b) => b.show_if.as_ref(),
            Block::Number(b) => b.show_if.as_ref(),
            Block::Date(b) => b.show_if.as_ref(),
            Block::Toggle(b) => b.show_if.as_ref(),
            Block::Rows(b) => b.show_if.as_ref(),
        }
    }

    /// Whether an input may be left blank. Content blocks are never
    /// required.
    pub fn is_optional(&self) -> bool {
        match self {
            Block::Choice(b) => b.optional,
            Block::Multi(b) => b.optional,
            Block::Field(b) => b.optional,
            Block::Number(b) => b.optional,
            Block::Date(b) => b.optional,
            Block::Toggle(b) => b.optional,
            Block::Rows(b) => b.optional,
            Block::Text(_)
            | Block::Callout(_)
            | Block::Table(_)
            | Block::Code(_)
            | Block::Diff(_)
            | Block::Image(_)
            | Block::Group(_) => true,
        }
    }

    /// Whether the block's value goes into the answer.
    pub fn is_input(&self) -> bool {
        !matches!(
            self,
            Block::Text(_)
                | Block::Callout(_)
                | Block::Table(_)
                | Block::Code(_)
                | Block::Diff(_)
                | Block::Image(_)
                | Block::Group(_)
        )
    }
}

data_shape!(BlocksData {
    /// Read as plain JSON and walked by hand, so an error inside a block
    /// keeps its path; [`BlocksPage::blocks`] holds them parsed.
    blocks: Vec<Value>,
    #[serde(default = "yes")]
    allow_note: bool,
});

objects_only!(BlocksData);

/// A blocks page's version data and its parsed block tree.
#[derive(Debug, Clone, PartialEq)]
pub struct BlocksPage {
    pub data: BlocksData,
    pub blocks: Vec<Block>,
}

fn parse_blocks(list: &[Value], path: &str) -> Result<Vec<Block>, Error> {
    list.iter()
        .enumerate()
        .map(|(i, value)| parse_block(value, &format!("{path}[{i}]")))
        .collect()
}

/// Reads `type`, then parses the rest of the block as that type's struct,
/// so every error names its path through the tree.
fn parse_block(value: &Value, path: &str) -> Result<Block, Error> {
    let Value::Object(fields) = value else {
        return Err(invalid(path.to_owned()));
    };
    let kind = fields
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(format!("{path}.type")))?;
    let mut rest = fields.clone();
    rest.remove("type");
    let rest = Value::Object(rest);
    Ok(match kind {
        "text" => Block::Text(typed_at(&rest, path)?),
        "callout" => Block::Callout(typed_at(&rest, path)?),
        "table" => Block::Table(typed_at(&rest, path)?),
        "code" => Block::Code(typed_at(&rest, path)?),
        "diff" => Block::Diff(typed_at(&rest, path)?),
        "image" => Block::Image(typed_at(&rest, path)?),
        "group" => {
            let group: GroupFields = typed_at(&rest, path)?;
            Block::Group(GroupBlock {
                blocks: parse_blocks(&group.blocks, &format!("{path}.blocks"))?,
                id: group.id,
                show_if: group.show_if,
                title: group.title,
                folded: group.folded,
            })
        }
        "choice" => Block::Choice(typed_at(&rest, path)?),
        "multi" => Block::Multi(typed_at(&rest, path)?),
        "field" => Block::Field(typed_at(&rest, path)?),
        "number" => Block::Number(typed_at(&rest, path)?),
        "date" => Block::Date(typed_at(&rest, path)?),
        "toggle" => Block::Toggle(typed_at(&rest, path)?),
        "rows" => Block::Rows(typed_at(&rest, path)?),
        _ => return Err(invalid(format!("{path}.type"))),
    })
}

/// The publish checks beyond shape: one walk in reading order.
fn check_blocks(blocks: &[Block]) -> Result<(), Error> {
    if blocks.is_empty() {
        return Err(invalid("blocks".into()));
    }
    BlockWalk::default().list(blocks, "blocks", 0, false)
}

#[derive(Default)]
struct BlockWalk<'a> {
    blocks: usize,
    inputs: usize,
    ids: HashSet<&'a str>,
    /// The inputs passed so far, by id: what a `showIf` may name.
    earlier: HashMap<&'a str, &'a Block>,
}

impl<'a> BlockWalk<'a> {
    fn list(
        &mut self,
        blocks: &'a [Block],
        path: &str,
        depth: usize,
        folded: bool,
    ) -> Result<(), Error> {
        for (i, block) in blocks.iter().enumerate() {
            self.block(block, &format!("{path}[{i}]"), depth, folded)?;
        }
        Ok(())
    }

    /// `depth` counts the groups around the block; `folded` is whether any
    /// of them starts folded.
    fn block(
        &mut self,
        block: &'a Block,
        at: &str,
        depth: usize,
        folded: bool,
    ) -> Result<(), Error> {
        self.blocks += 1;
        if block.is_input() {
            self.inputs += 1;
        }
        if self.blocks > MAX_BLOCKS || self.inputs > MAX_INPUTS {
            return Err(invalid("blocks".into()));
        }
        if let Some(id) = block.id()
            && (!is_block_id(id) || !self.ids.insert(id))
        {
            return Err(invalid(format!("{at}.id")));
        }
        if let Some(show_if) = block.show_if() {
            self.show_if(show_if, &format!("{at}.showIf"))?;
        }
        let field = |name: &str| invalid(format!("{at}.{name}"));
        let label = |text: &str| {
            if is_display_text(text) && text.chars().count() <= MAX_LABEL_CHARS {
                Ok(())
            } else {
                Err(field("label"))
            }
        };
        match block {
            Block::Text(TextBlock { body, .. }) | Block::Callout(CalloutBlock { body, .. }) => {
                if !is_display_text(body) {
                    return Err(field("body"));
                }
            }
            Block::Code(c) => {
                let language = c.language.chars().count();
                if !is_display_text(&c.language) || language > MAX_LANGUAGE_CHARS {
                    return Err(field("language"));
                }
                check_code_text(&c.source).map_err(|()| field("source"))?;
                check_short_title(c.title.as_deref()).map_err(|()| field("title"))?;
            }
            Block::Diff(d) => {
                check_code_text(&d.patch).map_err(|()| field("patch"))?;
                check_short_title(d.title.as_deref()).map_err(|()| field("title"))?;
            }
            Block::Image(b) => {
                check_images(at, &b.images)?;
                // The reader picks the frame here, so a cover would do nothing.
                if let Some(i) = b.images.iter().position(|image| image.cover) {
                    return Err(field(&format!("images[{i}].cover")));
                }
                check_short_title(b.caption.as_deref()).map_err(|()| field("caption"))?;
            }
            Block::Table(t) => {
                check_columns(at, &t.columns)?;
                if t.rows.len() > MAX_TABLE_ROWS {
                    return Err(field("rows"));
                }
                for (r, row) in t.rows.iter().enumerate() {
                    let path = format!("{at}.rows[{r}]");
                    if row.len() != t.columns.len() {
                        return Err(invalid(path));
                    }
                    check_cells(&path, row)?;
                }
            }
            Block::Group(g) => {
                if depth >= MAX_GROUP_DEPTH {
                    return Err(invalid(at.to_owned()));
                }
                if !is_display_text(&g.title) {
                    return Err(field("title"));
                }
                if g.blocks.is_empty() {
                    return Err(field("blocks"));
                }
                self.list(
                    &g.blocks,
                    &format!("{at}.blocks"),
                    depth + 1,
                    folded || g.folded,
                )?;
            }
            Block::Choice(c) => {
                label(&c.label)?;
                check_options(at, &c.options)?;
            }
            Block::Multi(m) => {
                label(&m.label)?;
                check_options(at, &m.options)?;
                if m.max.is_some_and(|max| max as usize > m.options.len()) {
                    return Err(field("max"));
                }
                if m.min < 1 || m.min as usize > m.max_picks() {
                    return Err(field("min"));
                }
            }
            Block::Field(f) => {
                label(&f.label)?;
                if !(1..=MAX_FIELD_CHARS).contains(&(f.max_length as usize)) {
                    return Err(field("maxLength"));
                }
            }
            Block::Number(n) => {
                label(&n.label)?;
                for (name, v) in [
                    ("min", n.min),
                    ("max", n.max),
                    ("step", n.step),
                    ("default", n.default),
                ] {
                    if v.is_some_and(|v| !in_number_range(v)) {
                        return Err(field(name));
                    }
                }
                if n.step.is_some_and(|step| step <= 0.0) {
                    return Err(field("step"));
                }
                if let (Some(lo), Some(hi)) = (n.min, n.max)
                    && lo > hi
                {
                    return Err(field("max"));
                }
                // Without `min`, steps count from 0, so the highest step at
                // or under `max` must still be a number the page allows.
                // With `min`, `min` itself is on a step and in range; with
                // neither `min` nor `max`, 0 is.
                if let (None, Some(hi), Some(step)) = (n.min, n.max, n.step) {
                    let steps = hi / step;
                    let steps = if (steps - steps.round()).abs() <= STEP_TOLERANCE {
                        steps.round()
                    } else {
                        steps.floor()
                    };
                    if steps * step < -MAX_NUMBER {
                        return Err(field("max"));
                    }
                }
                if n.control == NumberControl::Slider {
                    if n.min.is_none() {
                        return Err(field("min"));
                    }
                    if n.max.is_none() {
                        return Err(field("max"));
                    }
                }
                if n.unit
                    .as_ref()
                    .is_some_and(|u| u.chars().count() > MAX_UNIT_CHARS)
                {
                    return Err(field("unit"));
                }
                if let Some(v) = n.default
                    && (folded || !number_fits(n, v))
                {
                    return Err(field("default"));
                }
            }
            Block::Date(d) => {
                label(&d.label)?;
                for (name, v) in [("min", &d.min), ("max", &d.max), ("default", &d.default)] {
                    if v.as_deref().is_some_and(|v| !is_calendar_date(v)) {
                        return Err(field(name));
                    }
                }
                if let (Some(lo), Some(hi)) = (&d.min, &d.max)
                    && lo > hi
                {
                    return Err(field("max"));
                }
                if let Some(v) = &d.default
                    && (folded || !date_fits(d, v))
                {
                    return Err(field("default"));
                }
            }
            Block::Toggle(t) => {
                label(&t.label)?;
                if t.default.is_some() && folded {
                    return Err(field("default"));
                }
            }
            Block::Rows(r) => {
                label(&r.label)?;
                check_columns(at, &r.columns)?;
                if !(1..=MAX_INPUT_ROWS).contains(&r.rows.len()) {
                    return Err(field("rows"));
                }
                check_ids(
                    &format!("{at}.rows"),
                    r.rows.iter().map(|row| row.id.as_str()),
                )?;
                for (k, row) in r.rows.iter().enumerate() {
                    let path = format!("{at}.rows[{k}].cells");
                    if row.cells.len() != r.columns.len() {
                        return Err(invalid(path));
                    }
                    check_cells(&path, &row.cells)?;
                }
                if !(1..=MAX_ROW_CHOICES).contains(&r.choices.len()) {
                    return Err(field("choices"));
                }
                let mut seen = HashSet::new();
                if let Some(k) = r
                    .choices
                    .iter()
                    .position(|c| !is_display_text(c) || !seen.insert(c))
                {
                    return Err(invalid(format!("{at}.choices[{k}]")));
                }
            }
        }
        if block.is_input()
            && let Some(id) = block.id()
        {
            self.earlier.insert(id, block);
        }
        Ok(())
    }

    /// The condition names an earlier input, and its test fits that input
    /// (add-block-pages D4's table).
    fn show_if(&self, show_if: &ShowIf, at: &str) -> Result<(), Error> {
        let Some(input) = self.earlier.get(show_if.input.as_str()) else {
            return Err(invalid(format!("{at}.input")));
        };
        let takes_literals = matches!(
            input,
            Block::Choice(_) | Block::Number(_) | Block::Date(_) | Block::Toggle(_)
        );
        match &show_if.test {
            ShowIfTest::Answered(_) => {}
            ShowIfTest::Equals(literal) => {
                if !takes_literals || !literal_fits(input, literal) {
                    return Err(invalid(format!("{at}.equals")));
                }
            }
            ShowIfTest::In(literals) => {
                if !takes_literals || literals.is_empty() {
                    return Err(invalid(format!("{at}.in")));
                }
                if let Some(k) = literals.iter().position(|l| !literal_fits(input, l)) {
                    return Err(invalid(format!("{at}.in[{k}]")));
                }
            }
            ShowIfTest::Includes(option) => match input {
                Block::Multi(m) if m.options.iter().any(|o| &o.id == option) => {}
                _ => return Err(invalid(format!("{at}.includes"))),
            },
        }
        Ok(())
    }
}

/// Whether `literal` is a value `input` can hold: an option id of a choice,
/// a number for a number, a calendar date for a date, a boolean for a
/// toggle.
fn literal_fits(input: &Block, literal: &Literal) -> bool {
    match (input, literal) {
        (Block::Choice(c), Literal::Text(id)) => c.options.iter().any(|o| &o.id == id),
        (Block::Number(_), Literal::Number(v)) => in_number_range(*v),
        (Block::Date(_), Literal::Text(date)) => is_calendar_date(date),
        (Block::Toggle(_), Literal::Bool(_)) => true,
        _ => false,
    }
}

/// Within `min` and `max`, and on a step from `min` (or 0).
fn number_fits(input: &NumberInput, v: f64) -> bool {
    let within = input.min.is_none_or(|lo| v >= lo) && input.max.is_none_or(|hi| v <= hi);
    let on_step = input.step.is_none_or(|step| {
        let steps = (v - input.min.unwrap_or(0.0)) / step;
        (steps - steps.round()).abs() <= STEP_TOLERANCE
    });
    within && on_step
}

/// Within `min` and `max`; `YYYY-MM-DD` text sorts as the dates do.
fn date_fits(input: &DateInput, v: &str) -> bool {
    input.min.as_deref().is_none_or(|lo| v >= lo) && input.max.as_deref().is_none_or(|hi| v <= hi)
}

fn in_number_range(v: f64) -> bool {
    v.is_finite() && v.abs() <= MAX_NUMBER
}

/// 1 to [`MAX_ID_CHARS`] characters of `a-z`, `0-9`, `-` and `_`.
pub fn is_block_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_CHARS
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// Option and row ids: block-id characters, unique within their list.
fn check_ids<'a>(list: &str, ids: impl Iterator<Item = &'a str>) -> Result<(), Error> {
    let mut seen = HashSet::new();
    for (i, id) in ids.enumerate() {
        if !is_block_id(id) || !seen.insert(id) {
            return Err(invalid(format!("{list}[{i}].id")));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Report charts

/// Most series in a line or bar chart, and in one chart's state.
pub const MAX_SERIES: usize = 8;
/// Most series in a scatter chart.
pub const MAX_SCATTER_SERIES: usize = 3;
/// Most categories in a bar chart.
pub const MAX_BAR_CATEGORIES: usize = 100;
/// Most points in one series.
pub const MAX_POINTS_PER_SERIES: usize = 50_000;
/// Longest chart id. An id is 1 to this many of `[a-z0-9-]`.
pub const MAX_CHART_ID_CHARS: usize = 64;
/// Longest chart title, in characters.
pub const MAX_CHART_TITLE_CHARS: usize = 200;
/// Longest axis label, in characters.
pub const MAX_AXIS_LABEL_CHARS: usize = 80;
/// Longest series name, in characters.
pub const MAX_SERIES_NAME_CHARS: usize = 80;
/// Longest bar category, in characters.
pub const MAX_CATEGORY_CHARS: usize = 80;

string_choice!(ChartType {
    Line => "line",
    Bar => "bar",
    Scatter => "scatter",
});

string_choice!(AxisScale {
    Linear => "linear",
    Log => "log",
});

/// The JSON object in a Markdown report's chart block.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
pub struct ChartSpec {
    /// Keys the chart's live state, `state.charts[id]`.
    pub id: String,
    #[serde(rename = "type")]
    pub chart_type: ChartType,
    pub title: String,
    pub x: Option<Axis>,
    pub y: Option<Axis>,
    /// Empty or left out, the chart waits for its state.
    #[serde(default)]
    pub series: Vec<Series>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
pub struct Axis {
    pub label: Option<String>,
    pub unit: Option<String>,
    /// Linear when left out.
    pub scale: Option<AxisScale>,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// One named run of points. `null` in `y` is a gap.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
pub struct Series {
    pub name: String,
    /// Left out, the points sit at positions 1, 2, 3 ….
    pub x: Option<SeriesX>,
    pub y: Vec<Option<f64>>,
}

/// A series' `x`: all numbers or all strings (bar categories). An empty
/// list reads as numbers.
#[derive(Debug, Clone, PartialEq)]
pub enum SeriesX {
    Numbers(Vec<f64>),
    Categories(Vec<String>),
}

/// `state.charts[id]`: series that replace the chart block's own.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
pub struct ChartState {
    pub series: Vec<Series>,
}

objects_only!(ChartSpec, Axis, Series, ChartState);

impl<'de> Deserialize<'de> for SeriesX {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        /// One `x` value, before the list's kind is known.
        enum Point {
            Number(f64),
            Category(String),
        }

        impl<'de> Deserialize<'de> for Point {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct PointVisitor;
                impl Visitor<'_> for PointVisitor {
                    type Value = Point;
                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str("a number or a string")
                    }
                    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Point, E> {
                        Ok(Point::Number(v as f64))
                    }
                    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Point, E> {
                        Ok(Point::Number(v as f64))
                    }
                    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Point, E> {
                        Ok(Point::Number(v))
                    }
                    fn visit_str<E: de::Error>(self, v: &str) -> Result<Point, E> {
                        Ok(Point::Category(v.to_owned()))
                    }
                }
                d.deserialize_any(PointVisitor)
            }
        }

        struct ListVisitor;
        impl<'de> Visitor<'de> for ListVisitor {
            type Value = SeriesX;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a list of numbers or a list of strings")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<SeriesX, A::Error> {
                let mut numbers = Vec::new();
                let mut categories = Vec::new();
                while let Some(point) = seq.next_element::<Point>()? {
                    match point {
                        Point::Number(n) => numbers.push(n),
                        Point::Category(c) => categories.push(c),
                    }
                }
                match (numbers.is_empty(), categories.is_empty()) {
                    (_, true) => Ok(SeriesX::Numbers(numbers)),
                    (true, false) => Ok(SeriesX::Categories(categories)),
                    (false, false) => Err(de::Error::custom("numbers and strings mixed")),
                }
            }
        }
        d.deserialize_seq(ListVisitor)
    }
}

/// How a Markdown report body is parsed, by the renderer and by the chart
/// block check alike: tables and strikethrough on, task lists off.
pub const REPORT_MARKDOWN_OPTIONS: Options =
    Options::ENABLE_TABLES.union(Options::ENABLE_STRIKETHROUGH);

/// The chart blocks of a Markdown body, in body order, each with its chart
/// index and its text. A chart block is a fenced code block whose info
/// string's first word (up to the first space, as the report renderer
/// splits it for its `language-` class) is exactly `chart`. The body is
/// parsed with [`REPORT_MARKDOWN_OPTIONS`].
pub fn chart_blocks(body: &str) -> Vec<(usize, String)> {
    let mut blocks = Vec::new();
    let mut open: Option<String> = None;
    for event in Parser::new_ext(body, REPORT_MARKDOWN_OPTIONS) {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                if info.split(' ').next() == Some("chart") =>
            {
                open = Some(String::new());
            }
            Event::Text(text) => {
                if let Some(block) = open.as_mut() {
                    block.push_str(&text);
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(block) = open.take() {
                    blocks.push(block);
                }
            }
            _ => {}
        }
    }
    blocks.into_iter().enumerate().collect()
}

/// Checks every chart block of a Markdown report body. Errors name the
/// block as `body.charts[<i>]`.
fn check_chart_blocks(body: &str) -> Result<(), Error> {
    let mut ids = HashSet::new();
    for (i, text) in chart_blocks(body) {
        let at = format!("body.charts[{i}]");
        check_text_depth(text.as_bytes(), MAX_DEPTH).map_err(|_| invalid(at.clone()))?;
        let value: Value = serde_json::from_str(&text).map_err(|_| invalid(at.clone()))?;
        let spec: ChartSpec = typed(&value, "", &[]).map_err(|e| match e {
            Error::InvalidData { path } if path.is_empty() => invalid(at.clone()),
            Error::InvalidData { path } => invalid(format!("{at}.{path}")),
            other => other,
        })?;
        spec.check(&at)?;
        if !ids.insert(spec.id) {
            return Err(invalid(format!("{at}.id")));
        }
    }
    Ok(())
}

/// A block input's options: 1 to `MAX_OPTIONS`, ids valid and unique,
/// names not blank, images as [`check_images`] says. Options pages don't
/// use this.
fn check_options(at: &str, options: &[QuestionOption]) -> Result<(), Error> {
    if !(1..=MAX_OPTIONS).contains(&options.len()) {
        return Err(invalid(format!("{at}.options")));
    }
    check_ids(
        &format!("{at}.options"),
        options.iter().map(|o| o.id.as_str()),
    )?;
    for (k, option) in options.iter().enumerate() {
        let at = format!("{at}.options[{k}]");
        if !is_display_text(&option.name) {
            return Err(invalid(format!("{at}.name")));
        }
        check_opt_images(&at, &option.images)?;
    }
    Ok(())
}

/// Text a block shows as its label, title, body, option name or row
/// choice: something other than white space.
pub(crate) fn is_display_text(text: &str) -> bool {
    !text.trim().is_empty()
}

pub(crate) fn is_opt_text(text: Option<&str>) -> bool {
    text.is_some_and(is_display_text)
}

/// A `code` source or `diff` patch (add-code-blocks D9): more than white
/// space, at most [`MAX_CODE_BYTES`] and [`MAX_CODE_LINES`].
fn check_code_text(text: &str) -> Result<(), ()> {
    let lines = text
        .strip_suffix('\n')
        .unwrap_or(text)
        .matches('\n')
        .count()
        + 1;
    if is_display_text(text) && text.len() <= MAX_CODE_BYTES && lines <= MAX_CODE_LINES {
        Ok(())
    } else {
        Err(())
    }
}

/// A `code` or `diff` title or an `image` caption: 1 to [`MAX_LABEL_CHARS`]
/// code points, more than white space.
fn check_short_title(title: Option<&str>) -> Result<(), ()> {
    match title {
        Some(t) if !is_display_text(t) || t.chars().count() > MAX_LABEL_CHARS => Err(()),
        _ => Ok(()),
    }
}

fn check_columns(at: &str, columns: &[String]) -> Result<(), Error> {
    if (1..=MAX_TABLE_COLUMNS).contains(&columns.len()) {
        Ok(())
    } else {
        Err(invalid(format!("{at}.columns")))
    }
}

fn check_cells(path: &str, cells: &[Cell]) -> Result<(), Error> {
    match cells
        .iter()
        .position(|c| matches!(c, Cell::Number(v) if !in_number_range(*v)))
    {
        Some(c) => Err(invalid(format!("{path}[{c}]"))),
        None => Ok(()),
    }
}

fn one() -> u32 {
    1
}

fn max_field_chars() -> u32 {
    MAX_FIELD_CHARS as u32
}

fn box_control() -> NumberControl {
    NumberControl::Box
}

impl ChartSpec {
    /// The field and series rules a spec's type sets. `at` is the spec's
    /// path.
    fn check(&self, at: &str) -> Result<(), Error> {
        if !is_chart_id(&self.id) {
            return Err(invalid(format!("{at}.id")));
        }
        if !chars_within(&self.title, 1, MAX_CHART_TITLE_CHARS) {
            return Err(invalid(format!("{at}.title")));
        }
        for (name, axis) in [("x", &self.x), ("y", &self.y)] {
            if let Some(axis) = axis {
                axis.check(&format!("{at}.{name}"))?;
            }
        }
        let bar = self.chart_type == ChartType::Bar;
        if bar && let Some(x) = &self.x {
            for (field, given) in [
                ("scale", x.scale.is_some()),
                ("min", x.min.is_some()),
                ("max", x.max.is_some()),
            ] {
                if given {
                    return Err(invalid(format!("{at}.x.{field}")));
                }
            }
        }

        let most = match self.chart_type {
            ChartType::Scatter => MAX_SCATTER_SERIES,
            ChartType::Line | ChartType::Bar => MAX_SERIES,
        };
        if self.series.len() > most {
            return Err(invalid(format!("{at}.series")));
        }
        check_series(&format!("{at}.series"), &self.series)?;

        let first = self.series.first();
        for (j, s) in self.series.iter().enumerate() {
            let at = format!("{at}.series[{j}]");
            match (self.chart_type, &s.x) {
                (ChartType::Bar, Some(SeriesX::Numbers(n))) if !n.is_empty() => {
                    return Err(invalid(format!("{at}.x")));
                }
                (ChartType::Line | ChartType::Scatter, Some(SeriesX::Categories(_))) => {
                    return Err(invalid(format!("{at}.x")));
                }
                (ChartType::Line, Some(SeriesX::Numbers(xs))) => {
                    if let Some(k) = (1..xs.len()).find(|&k| xs[k] < xs[k - 1]) {
                        return Err(invalid(format!("{at}.x[{k}]")));
                    }
                }
                _ => {}
            }
            if bar {
                if s.y.len() > MAX_BAR_CATEGORIES {
                    return Err(invalid(format!("{at}.y")));
                }
                if let Some(first) = first {
                    if s.y.len() != first.y.len() {
                        return Err(invalid(format!("{at}.y")));
                    }
                    if s.x != first.x {
                        return Err(invalid(format!("{at}.x")));
                    }
                }
            }
        }
        Ok(())
    }
}

impl Axis {
    fn check(&self, at: &str) -> Result<(), Error> {
        let within =
            |text: &Option<String>, max| text.as_deref().is_none_or(|t| chars_within(t, 0, max));
        if !within(&self.label, MAX_AXIS_LABEL_CHARS) {
            return Err(invalid(format!("{at}.label")));
        }
        if !within(&self.unit, MAX_UNIT_CHARS) {
            return Err(invalid(format!("{at}.unit")));
        }
        for (field, bound) in [("min", self.min), ("max", self.max)] {
            if bound.is_some_and(|b| !b.is_finite()) {
                return Err(invalid(format!("{at}.{field}")));
            }
        }
        if let (Some(min), Some(max)) = (self.min, self.max)
            && min >= max
        {
            return Err(invalid(format!("{at}.min")));
        }
        Ok(())
    }
}

/// The rules every series list meets, in a chart block or in state: names
/// of 1–80 characters unique in the list, at most 50,000 points, and an
/// `x` as long as `y` whose categories are 1–80 characters. `at` is the
/// list's path.
fn check_series(at: &str, series: &[Series]) -> Result<(), Error> {
    let mut names = HashSet::new();
    for (j, s) in series.iter().enumerate() {
        let at = format!("{at}[{j}]");
        if !chars_within(&s.name, 1, MAX_SERIES_NAME_CHARS) || !names.insert(s.name.as_str()) {
            return Err(invalid(format!("{at}.name")));
        }
        if s.y.len() > MAX_POINTS_PER_SERIES {
            return Err(invalid(format!("{at}.y")));
        }
        let x_len = match &s.x {
            None => s.y.len(),
            Some(SeriesX::Numbers(n)) => n.len(),
            Some(SeriesX::Categories(c)) => c.len(),
        };
        if x_len != s.y.len() {
            return Err(invalid(format!("{at}.x")));
        }
        if let Some(SeriesX::Categories(c)) = &s.x
            && let Some(k) = c
                .iter()
                .position(|c| !chars_within(c, 1, MAX_CATEGORY_CHARS))
        {
            return Err(invalid(format!("{at}.x[{k}]")));
        }
    }
    Ok(())
}

/// 1–64 of `[a-z0-9-]`.
fn is_chart_id(id: &str) -> bool {
    (1..=MAX_CHART_ID_CHARS).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub(crate) fn chars_within(text: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&text.chars().count())
}

// ---------------------------------------------------------------------------
// Live state

/// `{heading, text, rows}`: the outcome an agent reports after acting.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct ResultBlock {
    pub heading: String,
    pub text: String,
    pub rows: Vec<ResultRow>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct ResultRow {
    pub name: String,
    pub url: Option<String>,
    pub outcome: String,
    pub note: Option<String>,
}

/// State of options, decisions, plan, draft and blocks pages.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct QuestionState {
    pub status: Option<String>,
    pub result: Option<ResultBlock>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub closed: bool,
    /// The agent is making the next version, so this one takes no Submit
    /// (rewriting-state-and-sent-threads D9).
    #[serde(default, deserialize_with = "null_as_default")]
    pub rewriting: bool,
    pub updated: Option<String>,
}

string_choice!(StepState {
    Pending => "pending",
    Running => "running",
    Pass => "pass",
    Fail => "fail",
    Skipped => "skipped",
});

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct Step {
    pub name: String,
    pub state: StepState,
    pub detail: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct ChecksState {
    pub status: Option<String>,
    pub updated: Option<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub order: Vec<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub steps: BTreeMap<String, Step>,
}

/// One row of a work page.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields, rename_all = "camelCase")]
pub struct WorkItem {
    pub name: String,
    pub url: Option<String>,
    pub repo: Option<String>,
    pub stage: String,
    pub pr: Option<Link>,
    pub waiting_on: Option<String>,
    pub next: Option<String>,
    pub page_url: Option<String>,
    pub updated: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct WorkState {
    #[serde(default, deserialize_with = "null_as_default")]
    pub items: BTreeMap<String, WorkItem>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct ReportState {
    pub status: Option<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub closed: bool,
    /// The agent is making the next version
    /// (rewriting-state-and-sent-threads D9).
    #[serde(default, deserialize_with = "null_as_default")]
    pub rewriting: bool,
    /// Live series by chart id. Kept by a new version.
    #[serde(default, deserialize_with = "null_as_default")]
    pub charts: BTreeMap<String, ChartState>,
}

objects_only!(
    ResultBlock,
    ResultRow,
    QuestionState,
    Step,
    ChecksState,
    WorkItem,
    WorkState,
    ReportState,
);

/// Live state parsed into its type's shape.
#[derive(Debug, Clone, PartialEq)]
pub enum PageState {
    /// Options, decisions, plan, draft and blocks pages.
    Question(QuestionState),
    Checks(ChecksState),
    Work(WorkState),
    Report(ReportState),
}

/// Parses and checks live state for `page_type`. Depth and node count are
/// checked first; size is checked by [`encode`].
pub fn parse_state(page_type: PageType, value: &Value) -> Result<PageState, Error> {
    check_structure(value)?;
    let state = match page_type {
        PageType::Options
        | PageType::Decisions
        | PageType::Plan
        | PageType::Draft
        | PageType::Blocks => PageState::Question(typed(value, "state", STATE_MAPS)?),
        PageType::Checks => PageState::Checks(typed(value, "state", STATE_MAPS)?),
        PageType::Work => PageState::Work(typed(value, "state", STATE_MAPS)?),
        PageType::Report => PageState::Report(typed(value, "state", STATE_MAPS)?),
    };
    match &state {
        PageState::Question(s) => {
            if let Some(result) = &s.result {
                for (i, row) in result.rows.iter().enumerate() {
                    check_opt_url(|| format!("result.rows[{i}].url"), &row.url)?;
                }
            }
        }
        PageState::Checks(s) => {
            for (key, step) in &s.steps {
                non_empty_key("steps", key)?;
                check_opt_url(|| key_path("steps", key) + ".url", &step.url)?;
            }
        }
        PageState::Work(s) => {
            for (key, row) in &s.items {
                non_empty_key("items", key)?;
                check_opt_url(|| key_path("items", key) + ".url", &row.url)?;
                check_opt_url(|| key_path("items", key) + ".pageUrl", &row.page_url)?;
                if let Some(pr) = &row.pr {
                    check_url(key_path("items", key) + ".pr.url", &pr.url)?;
                }
            }
        }
        PageState::Report(s) => {
            for (key, chart) in &s.charts {
                let at = key_path("charts", key);
                if !is_chart_id(key) {
                    return Err(invalid(at));
                }
                if chart.series.len() > MAX_SERIES {
                    return Err(invalid(format!("{at}.series")));
                }
                check_series(&format!("{at}.series"), &chart.series)?;
            }
        }
    }
    Ok(state)
}

// ---------------------------------------------------------------------------
// Answers

/// Largest answer data, and largest comment anchor, as compact JSON text.
pub const MAX_ANSWER_BYTES: usize = 32 * 1024;
/// Longest message or comment text, in characters.
pub const MAX_TEXT_CHARS: usize = 4_000;
/// Longest quote in a comment's anchor, in characters.
pub const MAX_QUOTE_CHARS: usize = 500;

/// Answer-payload fields whose keys are question, ask, draft or input ids.
/// Error paths bracket those keys: `answers["q1"]`, `decisions["a"].choice`,
/// `values["checkpoints"]["s1000"].choice`.
const ANSWER_MAPS: &[&str] = &["answers", "other", "decisions", "drafts", "values"];

/// Question id to option id, or question id to Other text.
pub type Picks = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct OptionsAnswer {
    pub answers: Picks,
    #[serde(default)]
    pub other: Picks,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct Decision {
    pub choice: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct DecisionsAnswer {
    pub decisions: BTreeMap<String, Decision>,
}

string_choice!(PlanVerdict {
    Approve => "approve",
    Changes => "changes",
});

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct PlanAnswer {
    pub answers: Picks,
    #[serde(default)]
    pub other: Picks,
    pub verdict: PlanVerdict,
    pub note: Option<String>,
}

string_choice!(DraftVerdict {
    Approve => "approve",
    Change => "change",
    Skip => "skip",
});

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct DraftReview {
    pub verdict: DraftVerdict,
    pub edited: bool,
    pub text: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct DraftAnswer {
    #[serde(default)]
    pub answers: Picks,
    #[serde(default)]
    pub other: Picks,
    pub drafts: BTreeMap<String, DraftReview>,
}

/// A value in a blocks answer, typed by its input: an option id, a list of
/// option ids, text, a number, a date, a boolean, or row picks. Kept as
/// JSON and checked against the input it answers.
pub type BlockValue = Value;

/// A blocks page's answer: values keyed by input id, Other text keyed by
/// `choice` id, and the page note. A blank input has no key.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct BlocksAnswer {
    pub values: BTreeMap<String, BlockValue>,
    #[serde(default)]
    pub other: Picks,
    /// Absent when blank; an explicit `null` is refused.
    #[serde(default, deserialize_with = "present_text")]
    pub note: Option<String>,
}

/// One row's pick in a `rows` value.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct RowPick {
    pub choice: String,
    /// Absent when blank; an explicit `null` is refused.
    #[serde(default, deserialize_with = "present_text")]
    pub note: Option<String>,
}

/// The payload of a comment. With `ask`, the person wants an answer, and
/// nothing changed because of it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct CommentAnswer {
    pub text: String,
    /// `true` when present; any other value is refused.
    #[serde(default, deserialize_with = "only_true")]
    pub ask: Option<bool>,
}

/// The payload of a message. A reply-back names its thread: the id of the
/// thread's first entry, checked against the store when it is submitted.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct MessageAnswer {
    pub text: String,
    /// Absent for a message outside any thread; an explicit `null` is
    /// refused.
    #[serde(default, deserialize_with = "present_text")]
    pub thread: Option<String>,
}

/// Where a comment sits. On an item: words in one of its parts (`part`,
/// `start` and `end`), or the whole item (none of the three). On a report
/// without an `item`: words in its body. An explicit `null` is refused for
/// every field.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct Anchor {
    #[serde(default, deserialize_with = "present")]
    pub item: Option<CommentItem>,
    #[serde(default, deserialize_with = "present")]
    pub part: Option<String>,
    /// Offsets in UTF-16 code units into the part's text (or the report's)
    /// as the UI draws it. Hints: only `start <= end` is checked.
    #[serde(default, deserialize_with = "present")]
    pub start: Option<u64>,
    #[serde(default, deserialize_with = "present")]
    pub end: Option<u64>,
    /// The selected text, or a whole item's name.
    pub quote: String,
    /// The selection's place in a `source` or `patch`.
    #[serde(default, deserialize_with = "present")]
    pub code: Option<CodeAt>,
}

objects_only!(
    OptionsAnswer,
    Decision,
    DecisionsAnswer,
    PlanAnswer,
    DraftReview,
    DraftAnswer,
    BlocksAnswer,
    RowPick,
    CommentAnswer,
    MessageAnswer,
    Anchor,
);

/// Submit rule 2, the size limits: answer data and anchor within 32 KiB
/// (and the JSON depth and node limits), message and comment text within
/// 4,000 characters, and an anchor's quote within 500. Returns the compact
/// JSON text of the data and the anchor.
pub fn encode_answer(
    kind: AnswerKind,
    data: &Value,
    anchor: Option<&Value>,
) -> Result<(String, Option<String>), Error> {
    let data_text = encode_within(data, MAX_ANSWER_BYTES)?;
    let anchor_text = anchor
        .map(|a| encode_within(a, MAX_ANSWER_BYTES))
        .transpose()?;
    let too_long = |v: Option<&Value>, max: usize| {
        v.and_then(Value::as_str)
            .is_some_and(|t| t.chars().count() > max)
    };
    if kind != AnswerKind::Answer && too_long(data.get("text"), MAX_TEXT_CHARS) {
        return Err(Error::TooLarge { what: "chars" });
    }
    if kind == AnswerKind::Comment && too_long(anchor.and_then(|a| a.get("quote")), MAX_QUOTE_CHARS)
    {
        return Err(Error::TooLarge { what: "chars" });
    }
    Ok((data_text, anchor_text))
}

/// Submit rule 4: the kind is allowed on the page type, and the payload
/// (and a comment's anchor) has the kind's shape. An `Answer` is also
/// checked against `version_data`, the version it answers: its ids exist
/// there, a decision's choice is offered, Other text and an options note are
/// allowed, and every required question (and ask, unless `allowPartial`) is
/// answered. A blocks answer is checked as [`check_block_answer`] says, and
/// a comment's anchor as [`check_anchor`] says, against the version it names.
pub fn check_answer(
    page_type: PageType,
    version_data: &Value,
    kind: AnswerKind,
    data: &Value,
    anchor: Option<&Value>,
) -> Result<(), Error> {
    let allowed = match kind {
        AnswerKind::Answer => matches!(
            page_type,
            PageType::Options
                | PageType::Decisions
                | PageType::Plan
                | PageType::Draft
                | PageType::Blocks
        ),
        AnswerKind::Message | AnswerKind::Comment => true,
    };
    if !allowed {
        return Err(invalid("kind".into()));
    }
    if anchor.is_some() != (kind == AnswerKind::Comment) {
        return Err(invalid("anchor".into()));
    }

    match kind {
        AnswerKind::Message => {
            typed::<MessageAnswer>(data, "data", &[])?;
        }
        AnswerKind::Comment => {
            typed::<CommentAnswer>(data, "data", &[])?;
            let anchor = anchor.ok_or_else(|| invalid("anchor".into()))?;
            check_anchor(page_type, version_data, anchor)?;
        }
        AnswerKind::Answer => match parse_data(page_type, version_data)? {
            PageData::Options(page) => {
                let a: OptionsAnswer = typed(data, "data", ANSWER_MAPS)?;
                check_picks(&page.questions, &a.answers, &a.other)?;
                if a.note.is_some() && !page.allow_note {
                    return Err(invalid("note".into()));
                }
            }
            PageData::Decisions(page) => {
                let a: DecisionsAnswer = typed(data, "data", ANSWER_MAPS)?;
                check_decisions(&page, &a)?;
            }
            PageData::Plan(page) => {
                let a: PlanAnswer = typed(data, "data", ANSWER_MAPS)?;
                check_picks(&page.questions, &a.answers, &a.other)?;
            }
            PageData::Draft(page) => {
                let a: DraftAnswer = typed(data, "data", ANSWER_MAPS)?;
                if let Some(id) = a
                    .drafts
                    .keys()
                    .find(|id| !page.drafts.iter().any(|d| &d.id == *id))
                {
                    return Err(invalid(key_path("drafts", id)));
                }
                check_picks(&page.questions, &a.answers, &a.other)?;
            }
            PageData::Blocks(page) => {
                let a: BlocksAnswer = typed(data, "data", ANSWER_MAPS)?;
                check_block_answer(&page, &a)?;
            }
            // Refused by the kind check above.
            PageData::Checks(_) | PageData::Work(_) | PageData::Report(_) => {
                return Err(invalid("kind".into()));
            }
        },
    }
    Ok(())
}

/// A comment's anchor. Without an `item` it is on a report's body, and has
/// both offsets. With one, `part`, `start` and `end` are all there or all
/// absent, the quote isn't blank, the item and part are in the version (see
/// [`check_item`]), and `code` is only on a block's `source` or `patch`.
/// Offsets run forwards. An error inside `item` or `code` names that field.
fn check_anchor(page_type: PageType, version_data: &Value, anchor: &Value) -> Result<(), Error> {
    let at = |field: &str| invalid(format!("anchor.{field}"));
    let anchor: Anchor = typed(anchor, "", &[]).map_err(|e| match e {
        Error::InvalidData { path } if path.is_empty() => invalid("anchor".into()),
        Error::InvalidData { path } => match path.split(['.', '[']).next() {
            Some(field @ ("item" | "code")) => at(field),
            _ => at(&path),
        },
        other => other,
    })?;
    let part = anchor.part.as_deref();

    if anchor.item.is_none() {
        if page_type != PageType::Report {
            return Err(at("item"));
        }
        if part.is_some() {
            return Err(at("part"));
        }
    } else if part.is_none() && (anchor.start.is_some() || anchor.end.is_some()) {
        return Err(at("part"));
    }
    if anchor.item.is_none() || part.is_some() {
        let start = anchor.start.ok_or_else(|| at("start"))?;
        let end = anchor.end.ok_or_else(|| at("end"))?;
        if start > end {
            return Err(at("end"));
        }
    }
    if let Some(item) = &anchor.item {
        if !is_display_text(&anchor.quote) {
            return Err(at("quote"));
        }
        check_item(page_type, &parse_data(page_type, version_data)?, item, part)?;
    }
    // Only a code block has a `source`, and only a diff block a `patch`.
    if let Some(code) = &anchor.code
        && !(matches!(part, Some("source" | "patch")) && code.is_valid())
    {
        return Err(at("code"));
    }
    Ok(())
}

/// Picked options must be listed under their question, Other text needs a
/// question that allows it, and every question that isn't optional needs a
/// pick or Other text.
fn check_picks(questions: &[Question], answers: &Picks, other: &Picks) -> Result<(), Error> {
    let find = |id: &str| questions.iter().find(|q| q.id == id);
    for (qid, oid) in answers {
        match find(qid) {
            Some(q) if q.options.iter().any(|o| &o.id == oid) => {}
            _ => return Err(invalid(key_path("answers", qid))),
        }
    }
    for qid in other.keys() {
        match find(qid) {
            Some(q) if q.other => {}
            _ => return Err(invalid(key_path("other", qid))),
        }
    }
    if let Some(q) = questions
        .iter()
        .find(|q| !q.optional && !answers.contains_key(&q.id) && !other.contains_key(&q.id))
    {
        return Err(invalid(key_path("answers", &q.id)));
    }
    Ok(())
}

/// Each decision names an ask and one of its choices; every ask is decided
/// unless the page sets `allowPartial`.
fn check_decisions(page: &DecisionsData, answer: &DecisionsAnswer) -> Result<(), Error> {
    for (id, decision) in &answer.decisions {
        let Some(ask) = page.asks.iter().find(|a| &a.id == id) else {
            return Err(invalid(key_path("decisions", id)));
        };
        if !ask.buttons().contains(&decision.choice.as_str()) {
            return Err(invalid(key_path("decisions", id) + ".choice"));
        }
    }
    if !page.allow_partial
        && let Some(ask) = page
            .asks
            .iter()
            .find(|a| !answer.decisions.contains_key(&a.id))
    {
        return Err(invalid(key_path("decisions", &ask.id)));
    }
    Ok(())
}

/// A blocks answer, after its shape, in add-block-pages D3's order: (2) every
/// key is an input on the version, Other text only for a `choice` with `other`
/// on and never beside a value; (3) each value fits its input, and Other text
/// is 1 to 4,000 code points; (4) no hidden input has a value or Other text;
/// (5) every visible required input has one; (6) a note only when the page
/// allows it. Types come before visibility, so a badly typed value is named
/// for itself and never decides what else is shown.
fn check_block_answer(page: &BlocksPage, answer: &BlocksAnswer) -> Result<(), Error> {
    let inputs = block_inputs(&page.blocks);
    let by_id: HashMap<&str, &Block> = inputs.iter().map(|(id, b)| (*id, *b)).collect();
    if let Some(id) = answer
        .values
        .keys()
        .find(|id| !by_id.contains_key(id.as_str()))
    {
        return Err(invalid(key_path("values", id)));
    }
    for id in answer.other.keys() {
        match by_id.get(id.as_str()) {
            Some(Block::Choice(c)) if c.other && !answer.values.contains_key(id) => {}
            _ => return Err(invalid(key_path("other", id))),
        }
    }

    for (id, input) in &inputs {
        if let Some(value) = answer.values.get(*id) {
            check_block_value(input, value, &key_path("values", id))?;
        }
        if let Some(text) = answer.other.get(*id)
            && !is_text_within(text, MAX_FIELD_CHARS)
        {
            return Err(invalid(key_path("other", id)));
        }
    }

    let visible = visible_inputs(&page.blocks, &answer.values, &answer.other);
    for (id, _) in inputs.iter().filter(|(id, _)| !visible.contains(id)) {
        if answer.values.contains_key(*id) {
            return Err(invalid(key_path("values", id)));
        }
        if answer.other.contains_key(*id) {
            return Err(invalid(key_path("other", id)));
        }
    }
    if let Some((id, _)) = inputs.iter().find(|(id, input)| {
        visible.contains(id)
            && !input.is_optional()
            && !answer.values.contains_key(*id)
            && !answer.other.contains_key(*id)
    }) {
        return Err(invalid(key_path("values", id)));
    }

    if answer.note.is_some() && !page.data.allow_note {
        return Err(invalid("note".into()));
    }
    Ok(())
}

/// Every input on the page with its id, in reading order, groups included.
fn block_inputs(blocks: &[Block]) -> Vec<(&str, &Block)> {
    fn walk<'a>(blocks: &'a [Block], out: &mut Vec<(&'a str, &'a Block)>) {
        for block in blocks {
            match block {
                Block::Group(g) => walk(&g.blocks, out),
                _ => {
                    if block.is_input()
                        && let Some(id) = block.id()
                    {
                        out.push((id, block));
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(blocks, &mut out);
    out
}

/// add-block-pages D3's check 3 for one value: its input's type and bounds.
/// `at` is the value's path, `values["id"]`; a blank value fails there.
fn check_block_value(input: &Block, value: &Value, at: &str) -> Result<(), Error> {
    let fits = match input {
        Block::Choice(c) => value
            .as_str()
            .is_some_and(|id| c.options.iter().any(|o| o.id == id)),
        Block::Multi(m) => {
            let Some(picks) = value.as_array() else {
                return Err(invalid(at.to_owned()));
            };
            let mut seen = HashSet::new();
            for (k, pick) in picks.iter().enumerate() {
                match pick.as_str() {
                    Some(id) if m.options.iter().any(|o| o.id == id) && seen.insert(id) => {}
                    _ => return Err(invalid(format!("{at}[{k}]"))),
                }
            }
            (m.min as usize..=m.max_picks()).contains(&picks.len())
        }
        Block::Field(f) => value
            .as_str()
            .is_some_and(|text| is_text_within(text, f.max_length as usize)),
        Block::Number(n) => value
            .as_f64()
            .is_some_and(|v| in_number_range(v) && number_fits(n, v)),
        Block::Date(d) => value
            .as_str()
            .is_some_and(|v| is_calendar_date(v) && date_fits(d, v)),
        Block::Toggle(_) => value.is_boolean(),
        Block::Rows(r) => return check_rows_value(r, value, at),
        Block::Text(_)
        | Block::Callout(_)
        | Block::Table(_)
        | Block::Code(_)
        | Block::Diff(_)
        | Block::Image(_)
        | Block::Group(_) => false,
    };
    if fits {
        Ok(())
    } else {
        Err(invalid(at.to_owned()))
    }
}

/// A `rows` value: an object of known row ids, each `{choice, note?}` with a
/// listed choice and, only when the input has `note` on, a note of 1 to
/// 4,000 code points. A required input needs every row.
fn check_rows_value(input: &RowsInput, value: &Value, at: &str) -> Result<(), Error> {
    let picks = match value.as_object() {
        Some(picks) if !picks.is_empty() => picks,
        _ => return Err(invalid(at.to_owned())),
    };
    let row_at = |row: &str| format!("{at}{}", key_path("", row));
    if let Some(row) = picks
        .keys()
        .find(|row| !input.rows.iter().any(|r| &r.id == *row))
    {
        return Err(invalid(row_at(row)));
    }
    for row in &input.rows {
        let path = row_at(&row.id);
        let Some(pick) = picks.get(&row.id) else {
            if input.optional {
                continue;
            }
            return Err(invalid(path));
        };
        let pick: RowPick = typed_at(pick, &path)?;
        if !input.choices.contains(&pick.choice) {
            return Err(invalid(format!("{path}.choice")));
        }
        if let Some(note) = &pick.note
            && !(input.note && is_text_within(note, MAX_FIELD_CHARS))
        {
            return Err(invalid(format!("{path}.note")));
        }
    }
    Ok(())
}

/// 1 to `max` code points.
fn is_text_within(text: &str, max: usize) -> bool {
    (1..=max).contains(&text.chars().count())
}

/// The ids of the inputs shown for these values (add-block-pages D4). One pass
/// in reading order: a block is shown when every group around it is shown and
/// its own `showIf` holds. A condition on an input that is hidden, absent or
/// blank (`null`, `""`, `[]`, `{}`) sees no value, so `equals`, `in` and
/// `includes` fail and `answered: false` holds. Other text answers a choice
/// but matches none of its options. Numbers compare as 64-bit floats.
pub fn visible_inputs<'a>(
    blocks: &'a [Block],
    values: &BTreeMap<String, BlockValue>,
    other: &Picks,
) -> HashSet<&'a str> {
    fn walk<'a>(
        blocks: &'a [Block],
        values: &BTreeMap<String, BlockValue>,
        other: &Picks,
        shown: &mut HashSet<&'a str>,
    ) {
        for block in blocks {
            if block
                .show_if()
                .is_some_and(|c| !holds(c, values, other, shown))
            {
                continue;
            }
            match block {
                Block::Group(g) => walk(&g.blocks, values, other, shown),
                _ => {
                    if block.is_input()
                        && let Some(id) = block.id()
                    {
                        shown.insert(id);
                    }
                }
            }
        }
    }
    let mut shown = HashSet::new();
    walk(blocks, values, other, &mut shown);
    shown
}

fn holds(
    condition: &ShowIf,
    values: &BTreeMap<String, BlockValue>,
    other: &Picks,
    shown: &HashSet<&str>,
) -> bool {
    let id = condition.input.as_str();
    let seen = shown.contains(id);
    let value = values.get(id).filter(|v| seen && !is_blank(v));
    let other_text = other.get(id).filter(|t| seen && !t.is_empty());
    match &condition.test {
        ShowIfTest::Answered(want) => (value.is_some() || other_text.is_some()) == *want,
        ShowIfTest::Equals(literal) => value.is_some_and(|v| literal_matches(literal, v)),
        ShowIfTest::In(literals) => {
            value.is_some_and(|v| literals.iter().any(|l| literal_matches(l, v)))
        }
        ShowIfTest::Includes(option) => value
            .and_then(Value::as_array)
            .is_some_and(|picks| picks.iter().any(|p| p.as_str() == Some(option))),
    }
}

/// `null`, `""`, `[]` or `{}`: a value that means "left blank".
fn is_blank(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        Value::Bool(_) | Value::Number(_) => false,
    }
}

/// Strict equality by JSON type; numbers by value as 64-bit floats, so `10`
/// equals `10.0` and `0` equals `-0`.
fn literal_matches(literal: &Literal, value: &Value) -> bool {
    match (literal, value) {
        (Literal::Text(t), Value::String(s)) => t == s,
        (Literal::Number(n), Value::Number(v)) => v.as_f64() == Some(*n),
        (Literal::Bool(b), Value::Bool(v)) => b == v,
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Helpers

/// Reads an explicit `null` as the field's default, the same as leaving the
/// field out. Used for the defaulted state fields.
fn null_as_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// An optional text field that, when present, must be text: `null` is
/// refused rather than read as absent. Use with `#[serde(default)]`.
fn present_text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

/// An optional flag that, when present, must be `true`. Use with
/// `#[serde(default)]`.
fn only_true<'de, D: Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
    match bool::deserialize(d)? {
        true => Ok(Some(true)),
        false => Err(de::Error::custom("only true")),
    }
}

fn yes() -> bool {
    true
}

fn default_done_days() -> u32 {
    14
}

fn default_stale_hours() -> u32 {
    48
}

/// State fields whose values are maps keyed by agent-chosen ids. Error paths
/// show those keys in brackets, `items["a.b"].url`, so a key can't be
/// mistaken for a field.
const STATE_MAPS: &[&str] = &["steps", "items", "charts"];

/// A map key as a path segment: `["key"]`, quoted as a JSON string.
fn key_path(map: &str, key: &str) -> String {
    format!("{map}[{}]", Value::from(key))
}

pub(crate) fn invalid(path: String) -> Error {
    Error::InvalidData { path }
}

/// Deserializes into a typed shape, turning any serde error into
/// `InvalidData` with the path of the offending field. `root` names the
/// whole document when the error is at the top. `maps` lists the top-level
/// fields whose keys are ids rather than field names.
fn typed<'de, T: Deserialize<'de>>(
    value: &'de Value,
    root: &str,
    maps: &[&str],
) -> Result<T, Error> {
    serde_path_to_error::deserialize(value).map_err(|e| {
        let mut path = String::new();
        for (i, segment) in e.path().iter().enumerate() {
            match segment {
                serde_path_to_error::Segment::Seq { index } => {
                    path.push_str(&format!("[{index}]"));
                }
                serde_path_to_error::Segment::Map { key }
                    if i == 1 && maps.contains(&path.as_str()) =>
                {
                    path = key_path(&path, key);
                }
                serde_path_to_error::Segment::Map { key } => push_key(&mut path, key),
                serde_path_to_error::Segment::Enum { variant } => push_key(&mut path, variant),
                serde_path_to_error::Segment::Unknown => push_key(&mut path, "?"),
            }
        }
        // A missing field is reported at its parent; add its name. (An
        // unknown field's path already ends with it.)
        if let Some(field) = missing_field(&e.inner().to_string()) {
            push_key(&mut path, &field);
        }
        if path.is_empty() {
            path = root.to_owned();
        }
        invalid(path)
    })
}

fn push_key(path: &mut String, key: &str) {
    if !path.is_empty() {
        path.push('.');
    }
    path.push_str(key);
}

/// [`typed`] for a value that sits at `prefix` inside the page data: error
/// paths are joined onto the prefix, and an error at the value itself is
/// reported at the prefix.
fn typed_at<T: DeserializeOwned>(value: &Value, prefix: &str) -> Result<T, Error> {
    typed(value, "", &[]).map_err(|e| match e {
        Error::InvalidData { path } if path.is_empty() => invalid(prefix.to_owned()),
        Error::InvalidData { path } if path.starts_with('[') => invalid(format!("{prefix}{path}")),
        Error::InvalidData { path } => invalid(format!("{prefix}.{path}")),
        other => other,
    })
}

/// Pulls the field name out of serde's "missing field `x`" message. The
/// message itself is never kept.
fn missing_field(message: &str) -> Option<String> {
    message
        .strip_prefix("missing field `")?
        .strip_suffix('`')
        .map(str::to_owned)
}

fn check_questions(list: &str, questions: &[Question]) -> Result<(), Error> {
    unique_ids(list, questions.iter().map(|q| q.id.as_str()))?;
    for (i, q) in questions.iter().enumerate() {
        unique_ids(
            &format!("{list}[{i}].options"),
            q.options.iter().map(|o| o.id.as_str()),
        )?;
        for (k, option) in q.options.iter().enumerate() {
            check_opt_images(&format!("{list}[{i}].options[{k}]"), &option.images)?;
        }
    }
    Ok(())
}

/// Ids must be non-empty and unique within their list; the error names the
/// first offending entry's `id`.
fn unique_ids<'a>(list: &str, ids: impl Iterator<Item = &'a str>) -> Result<(), Error> {
    let mut seen = HashSet::new();
    for (i, id) in ids.enumerate() {
        if id.is_empty() || !seen.insert(id) {
            return Err(invalid(format!("{list}[{i}].id")));
        }
    }
    Ok(())
}

fn non_empty_key(map: &str, key: &str) -> Result<(), Error> {
    if key.is_empty() {
        return Err(invalid(key_path(map, key)));
    }
    Ok(())
}

fn check_opt_url(path: impl FnOnce() -> String, url: &Option<String>) -> Result<(), Error> {
    match url {
        Some(url) => check_url(path(), url),
        None => Ok(()),
    }
}

/// A link must start with an allowed scheme (any case) and a colon. Anything
/// else, including relative links and leading spaces, is refused.
fn check_url(path: String, url: &str) -> Result<(), Error> {
    let allowed = url.split_once(':').is_some_and(|(scheme, _)| {
        LINK_SCHEMES
            .iter()
            .any(|ok| scheme.eq_ignore_ascii_case(ok))
    });
    if allowed { Ok(()) } else { Err(invalid(path)) }
}

/// `YYYY-MM-DD` naming a day that exists: `2026-02-31` is refused, and
/// `2028-02-29` is a leap day.
pub fn is_calendar_date(s: &str) -> bool {
    if !is_date(s) {
        return false;
    }
    let number = |r: std::ops::Range<usize>| s[r].parse::<u32>().unwrap_or(0);
    let (year, month, day) = (number(0..4), number(5..7), number(8..10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    day <= days
}

/// `YYYY-MM-DD` with a month of 01–12 and a day of 01–31.
fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    let digits = |r: std::ops::Range<usize>| b[r.clone()].iter().all(u8::is_ascii_digit);
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    if !(digits(0..4) && digits(5..7) && digits(8..10)) {
        return false;
    }
    let month = (b[5] - b'0') * 10 + (b[6] - b'0');
    let day = (b[8] - b'0') * 10 + (b[9] - b'0');
    (1..=12).contains(&month) && (1..=31).contains(&day)
}
