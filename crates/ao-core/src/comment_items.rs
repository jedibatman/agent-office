//! What a comment is on: an item of its page, one of the item's texts (a
//! part), and in code the line (add-comments-everywhere D11, D12).
//!
//! The browser reads the same items from a page's data. The shared cases in
//! `tests/fixtures/comment_items.json` hold both to one table, which is in
//! `docs/architecture/flows.md`.

use std::fmt;

use serde::Deserialize;
use serde::de::value::MapAccessDeserializer;
use serde::de::{self, Deserializer, MapAccess, Visitor};

use crate::error::Error;
use crate::model::PageType;
use crate::shapes::{
    Block, Cell, Choices, PageData, Question, QuestionOption, chars_within, invalid,
    is_display_text, objects_only, present, string_choice,
};

/// Longest step id a comment may name, in characters.
pub const MAX_STEP_ID_CHARS: usize = 200;

/// The item a comment is on, tagged by `kind`. `Summary` and `Result` are
/// empty structs because serde lets a unit variant carry unknown fields.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(
    remote = "Self",
    tag = "kind",
    rename_all = "lowercase",
    deny_unknown_fields
)]
pub enum CommentItem {
    Summary {},
    Question {
        id: String,
    },
    /// `of` is the question, or a blocks page's `choice` or `multi` input.
    Option {
        of: String,
        id: String,
    },
    Ask {
        id: String,
    },
    Section {
        index: usize,
        heading: String,
    },
    Draft {
        id: String,
    },
    Input {
        id: String,
    },
    /// A content block: by its `id`, or, when it has none, by its `type` and
    /// `path`, its position in each group from the top.
    Block {
        #[serde(default, deserialize_with = "present")]
        id: Option<String>,
        #[serde(default, rename = "type", deserialize_with = "present")]
        block_type: Option<String>,
        #[serde(default, deserialize_with = "present")]
        path: Option<Vec<usize>>,
    },
    Step {
        id: String,
    },
    Result {},
}

string_choice!(CodeSide {
    Old => "old",
    New => "new",
});

/// Where in a code or diff block a comment's selection starts, and the line
/// it ends on when that is a later one.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct CodeAt {
    #[serde(default, deserialize_with = "present")]
    pub file: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub side: Option<CodeSide>,
    pub line: u64,
    #[serde(default, deserialize_with = "present")]
    pub last: Option<u64>,
}

objects_only!(CommentItem, CodeAt);

impl CodeAt {
    /// Lines count from 1, `last` is a later line, and a side is a side of a
    /// file. Nothing is checked against the code.
    pub fn is_valid(&self) -> bool {
        self.line >= 1
            && self.last.is_none_or(|last| last > self.line)
            && (self.side.is_none() || self.file.is_some())
    }
}

/// Checks that `item` is of a kind its page type has and is in `page`, and
/// that it has `part`. Steps and the result live in state, which changes
/// within a version, so only their form and the part's name are checked.
pub fn check_item(
    page_type: PageType,
    page: &PageData,
    item: &CommentItem,
    part: Option<&str>,
) -> Result<(), Error> {
    let parts = parts_of(page_type, page, item).ok_or_else(|| invalid("anchor.item".to_owned()))?;
    match part {
        Some(part) if !parts.contains(&part) => Err(invalid("anchor.part".to_owned())),
        _ => Ok(()),
    }
}

/// The names of the item's parts, or `None` when the page has no such item.
/// A blank text isn't a part: there is nothing in it to select.
fn parts_of(page_type: PageType, page: &PageData, item: &CommentItem) -> Option<Vec<&'static str>> {
    match item {
        CommentItem::Summary {} => is_opt_text(summary(page)).then(|| vec!["summary"]),
        CommentItem::Question { id } => {
            let q = questions(page).iter().find(|q| &q.id == id)?;
            Some(present_parts([
                ("title", is_display_text(&q.title)),
                ("why", is_opt_text(q.why.as_deref())),
            ]))
        }
        CommentItem::Option { of, id } => {
            let option = options(page, of)?.iter().find(|o| &o.id == id)?;
            Some(present_parts([
                ("name", is_display_text(&option.name)),
                ("summary", is_opt_text(option.summary.as_deref())),
                ("why", is_opt_text(option.why.as_deref())),
                ("pros", any_text(&option.pros)),
                ("cons", any_text(&option.cons)),
                ("cost", is_opt_text(option.cost.as_deref())),
            ]))
        }
        CommentItem::Ask { id } => {
            let PageData::Decisions(d) = page else {
                return None;
            };
            let ask = d.asks.iter().find(|a| &a.id == id)?;
            Some(present_parts([
                ("name", is_display_text(&ask.name)),
                ("change", is_display_text(&ask.change)),
                ("reason", is_opt_text(ask.reason.as_deref())),
                ("ifRejected", is_opt_text(ask.if_rejected.as_deref())),
                ("risk", is_opt_text(ask.risk.as_deref())),
                ("choices", any_named_choice(ask.choices.as_ref())),
            ]))
        }
        CommentItem::Section { index, heading } => {
            let PageData::Plan(d) = page else {
                return None;
            };
            let section = d.sections.get(*index).filter(|s| &s.heading == heading)?;
            Some(present_parts([
                ("heading", is_display_text(&section.heading)),
                ("body", is_display_text(&section.body)),
            ]))
        }
        CommentItem::Draft { id } => {
            let PageData::Draft(d) = page else {
                return None;
            };
            let draft = d.drafts.iter().find(|x| &x.id == id)?;
            Some(present_parts([
                ("name", is_display_text(&draft.name)),
                ("why", is_opt_text(draft.why.as_deref())),
                ("text", is_display_text(&draft.text)),
            ]))
        }
        CommentItem::Input { id } => input_parts(block_by_id(blocks(page), id)?),
        CommentItem::Block {
            id,
            block_type,
            path,
        } => {
            let block = match (id, block_type, path) {
                (Some(id), None, None) => block_by_id(blocks(page), id)?,
                (None, Some(block_type), Some(path)) => block_at(blocks(page), path)
                    .filter(|b| b.id().is_none() && b.type_name() == block_type)?,
                _ => return None,
            };
            content_parts(block)
        }
        CommentItem::Step { id } => (page_type == PageType::Checks
            && chars_within(id, 1, MAX_STEP_ID_CHARS))
        .then(|| vec!["name", "detail"]),
        CommentItem::Result {} => matches!(
            page_type,
            PageType::Options
                | PageType::Decisions
                | PageType::Plan
                | PageType::Draft
                | PageType::Blocks
        )
        .then(|| vec!["heading", "text", "rows"]),
    }
}

/// An input's parts; `None` for a content block.
fn input_parts(block: &Block) -> Option<Vec<&'static str>> {
    let (label, help, cells) = match block {
        Block::Choice(b) => (&b.label, &b.help, false),
        Block::Multi(b) => (&b.label, &b.help, false),
        Block::Field(b) => (&b.label, &b.help, false),
        Block::Number(b) => (&b.label, &b.help, false),
        Block::Date(b) => (&b.label, &b.help, false),
        Block::Toggle(b) => (&b.label, &b.help, false),
        Block::Rows(b) => (
            &b.label,
            &b.help,
            any_cell(&b.columns, b.rows.iter().flat_map(|r| &r.cells)),
        ),
        Block::Text(_)
        | Block::Callout(_)
        | Block::Table(_)
        | Block::Code(_)
        | Block::Diff(_)
        | Block::Image(_)
        | Block::Group(_) => return None,
    };
    Some(present_parts([
        ("label", is_display_text(label)),
        ("help", is_opt_text(help.as_deref())),
        ("cells", cells),
    ]))
}

/// A content block's parts; `None` for an input, and for an image without a
/// caption, since pictures take no comment.
fn content_parts(block: &Block) -> Option<Vec<&'static str>> {
    match block {
        Block::Text(b) => Some(present_parts([("body", is_display_text(&b.body))])),
        Block::Callout(b) => Some(present_parts([("body", is_display_text(&b.body))])),
        Block::Table(b) => Some(present_parts([
            ("caption", is_opt_text(b.caption.as_deref())),
            ("cells", any_cell(&b.columns, b.rows.iter().flatten())),
        ])),
        Block::Code(b) => Some(present_parts([("source", is_display_text(&b.source))])),
        Block::Diff(b) => Some(present_parts([("patch", is_display_text(&b.patch))])),
        Block::Image(b) => is_opt_text(b.caption.as_deref()).then(|| vec!["caption"]),
        Block::Group(_) => Some(Vec::new()),
        Block::Choice(_)
        | Block::Multi(_)
        | Block::Field(_)
        | Block::Number(_)
        | Block::Date(_)
        | Block::Toggle(_)
        | Block::Rows(_) => None,
    }
}

fn summary(page: &PageData) -> Option<&str> {
    match page {
        PageData::Options(d) => &d.summary,
        PageData::Decisions(d) => &d.summary,
        PageData::Plan(d) => &d.summary,
        PageData::Draft(d) => &d.summary,
        PageData::Checks(d) => &d.summary,
        PageData::Work(d) => &d.summary,
        PageData::Report(d) => &d.summary,
        PageData::Blocks(page) => &page.data.summary,
    }
    .as_deref()
}

fn questions(page: &PageData) -> &[Question] {
    match page {
        PageData::Options(d) => &d.questions,
        PageData::Plan(d) => &d.questions,
        PageData::Draft(d) => &d.questions,
        _ => &[],
    }
}

/// The options of question `of`, or of the `choice` or `multi` input `of`.
fn options<'a>(page: &'a PageData, of: &str) -> Option<&'a [QuestionOption]> {
    if let Some(question) = questions(page).iter().find(|q| q.id == of) {
        return Some(&question.options);
    }
    match block_by_id(blocks(page), of)? {
        Block::Choice(b) => Some(&b.options),
        Block::Multi(b) => Some(&b.options),
        _ => None,
    }
}

fn blocks(page: &PageData) -> &[Block] {
    match page {
        PageData::Blocks(page) => &page.blocks,
        _ => &[],
    }
}

fn block_by_id<'a>(blocks: &'a [Block], id: &str) -> Option<&'a Block> {
    blocks.iter().find_map(|block| match block {
        block if block.id() == Some(id) => Some(block),
        Block::Group(group) => block_by_id(&group.blocks, id),
        _ => None,
    })
}

fn block_at<'a>(blocks: &'a [Block], path: &[usize]) -> Option<&'a Block> {
    let (first, rest) = path.split_first()?;
    let block = blocks.get(*first)?;
    match block {
        _ if rest.is_empty() => Some(block),
        Block::Group(group) => block_at(&group.blocks, rest),
        _ => None,
    }
}

fn present_parts<const N: usize>(parts: [(&'static str, bool); N]) -> Vec<&'static str> {
    parts
        .into_iter()
        .filter_map(|(name, there)| there.then_some(name))
        .collect()
}

fn is_opt_text(text: Option<&str>) -> bool {
    text.is_some_and(is_display_text)
}

fn any_text(texts: &[String]) -> bool {
    texts.iter().any(|t| is_display_text(t))
}

/// Whether named choices have any text: plain ones are only buttons, with
/// nothing to select.
fn any_named_choice(choices: Option<&Choices>) -> bool {
    match choices {
        Some(Choices::Named(choices)) => choices.iter().any(|c| {
            is_display_text(&c.name) || is_display_text(&c.effect) || is_opt_text(c.why.as_deref())
        }),
        Some(Choices::Plain(_)) | None => false,
    }
}

fn any_cell<'a>(columns: &[String], mut cells: impl Iterator<Item = &'a Cell>) -> bool {
    any_text(columns)
        || cells.any(|cell| match cell {
            Cell::Text(text) => is_display_text(text),
            Cell::Number(_) => true,
            Cell::Empty => false,
        })
}
