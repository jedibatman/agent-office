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

use std::collections::{BTreeMap, HashSet};
use std::fmt;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use serde::Deserialize;
use serde::de::value::MapAccessDeserializer;
use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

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
    pub risk: Option<String>,
    #[serde(default = "default_choices")]
    pub choices: Vec<String>,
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
}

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
    Ask,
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
/// Longest axis unit, in characters.
pub const MAX_UNIT_CHARS: usize = 24;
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

fn chars_within(text: &str, min: usize, max: usize) -> bool {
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

/// State of options, decisions, plan and draft pages.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct QuestionState {
    pub status: Option<String>,
    pub result: Option<ResultBlock>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub closed: bool,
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
    /// Options, decisions, plan and draft pages.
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
        PageType::Options | PageType::Decisions | PageType::Plan | PageType::Draft => {
            PageState::Question(typed(value, "state", STATE_MAPS)?)
        }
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

/// Answer-payload fields whose keys are question, ask or draft ids. Error
/// paths bracket those keys: `answers["q1"]`, `decisions["a"].choice`.
const ANSWER_MAPS: &[&str] = &["answers", "other", "decisions", "drafts"];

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

/// The payload of a message or a comment.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct TextAnswer {
    pub text: String,
}

/// Where a comment sits: character offsets into the report's text content,
/// plus the quoted text.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct Anchor {
    pub start: u64,
    pub end: u64,
    pub quote: String,
}

objects_only!(
    OptionsAnswer,
    Decision,
    DecisionsAnswer,
    PlanAnswer,
    DraftReview,
    DraftAnswer,
    TextAnswer,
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
/// allowed, and every
/// required question (and ask, unless `allowPartial`) is answered.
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
            PageType::Options | PageType::Decisions | PageType::Plan | PageType::Draft
        ),
        AnswerKind::Message => true,
        AnswerKind::Comment => page_type == PageType::Report,
    };
    if !allowed {
        return Err(invalid("kind".into()));
    }
    if anchor.is_some() != (kind == AnswerKind::Comment) {
        return Err(invalid("anchor".into()));
    }

    match kind {
        AnswerKind::Message => {
            typed::<TextAnswer>(data, "data", &[])?;
        }
        AnswerKind::Comment => {
            typed::<TextAnswer>(data, "data", &[])?;
            let anchor = anchor.ok_or_else(|| invalid("anchor".into()))?;
            let anchor: Anchor = typed(anchor, "anchor", &[]).map_err(|e| match e {
                Error::InvalidData { path } if path != "anchor" => {
                    invalid(format!("anchor.{path}"))
                }
                other => other,
            })?;
            if anchor.start > anchor.end {
                return Err(invalid("anchor.end".into()));
            }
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
            // Refused by the kind check above.
            PageData::Checks(_) | PageData::Work(_) | PageData::Report(_) => {
                return Err(invalid("kind".into()));
            }
        },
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
        if !ask.choices.contains(&decision.choice) {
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

fn yes() -> bool {
    true
}

fn default_choices() -> Vec<String> {
    ["Approve", "Reject", "Defer"].map(String::from).to_vec()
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

fn invalid(path: String) -> Error {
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
