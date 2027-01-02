//! The Claude Code plugin's files, its skill and the install steps in
//! `docs/operations.md`.

use std::path::PathBuf;

use ao_core::assets::{MAX_ASSET_BYTES, MAX_ASSET_SIDE, MAX_PAGE_ASSET_BYTES, UNUSED_ASSET_TTL_MS};
use ao_core::model::{AnswerKind, PageType};
use ao_core::pages::VERSIONS_KEPT;
use ao_core::shapes::{
    MAX_ALT_CHARS, MAX_FRAME_LABEL_CHARS, MAX_IMAGES, MAX_LABEL_CHARS, chart_blocks, check_answer,
    parse_data,
};
use serde_json::Value;

/// The five hooks the plugin runs, by Claude Code event name and the
/// `agent-office hook` event name.
const HOOKS: [(&str, &str); 5] = [
    ("SessionStart", "session-start"),
    ("UserPromptSubmit", "user-prompt-submit"),
    ("PreToolUse", "pre-tool-use"),
    ("PostToolUse", "post-tool-use"),
    ("Stop", "stop"),
];

fn repo_file(rel: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("can't read {rel}: {e}"))
}

fn repo_json(rel: &str) -> Value {
    serde_json::from_str(&repo_file(rel)).unwrap_or_else(|e| panic!("{rel} is not JSON: {e}"))
}

/// The skill Claude Code loads.
fn skill() -> String {
    agent_office::host::claude_code::plugin::skill_text().unwrap()
}

#[test]
fn plugin_hooks_run_the_hook_command() {
    let hooks = repo_json("plugin/hooks/hooks.json");
    let events = hooks["hooks"].as_object().expect("a `hooks` object");

    let mut names: Vec<&str> = events.keys().map(String::as_str).collect();
    names.sort_unstable();
    let mut expected: Vec<&str> = HOOKS.iter().map(|(name, _)| *name).collect();
    expected.sort_unstable();
    assert_eq!(names, expected, "exactly the five hook events");

    for (event, arg) in HOOKS {
        let groups = events[event].as_array().expect("a list of matcher groups");
        let commands: Vec<&Value> = groups
            .iter()
            .flat_map(|g| g["hooks"].as_array().expect("a `hooks` list"))
            .collect();
        assert_eq!(commands.len(), 1, "{event}: exactly one hook");
        let hook = commands[0];
        assert_eq!(hook["type"], "command", "{event}");
        assert_eq!(
            hook["command"],
            format!("agent-office hook {arg}").as_str(),
            "{event}"
        );
        assert_eq!(hook["timeout"], 10, "{event}");
        // PreToolUse runs only for the two tools that ask the owner.
        let matcher = match event {
            "PostToolUse" => Value::from("*"),
            "PreToolUse" => Value::from("AskUserQuestion|mcp__ccd_turn__wrap_up"),
            _ => Value::Null,
        };
        assert_eq!(groups[0]["matcher"], matcher, "{event}");
    }
}

#[test]
fn marketplace_lists_the_plugin() {
    let market = repo_json(".claude-plugin/marketplace.json");
    let plugin = repo_json("plugin/.claude-plugin/plugin.json");

    assert_eq!(market["name"], "agent-office");
    let listed = market["plugins"].as_array().expect("a `plugins` list");
    assert_eq!(listed.len(), 1, "one plugin");
    assert_eq!(listed[0]["name"], "agent-office");
    assert_eq!(listed[0]["source"], "./plugin");

    assert_eq!(plugin["name"], listed[0]["name"], "names match");
    for field in ["version", "description"] {
        let text = plugin[field].as_str().unwrap_or_default();
        assert!(!text.is_empty(), "plugin.json needs a {field}");
    }
}

#[test]
fn skill_covers_every_page_type() {
    let text = skill();
    let front = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map(|(front, _)| front)
        .expect("YAML front matter between `---` lines");
    let lines: Vec<&str> = front.lines().collect();
    assert!(
        lines.contains(&"name: agent-office"),
        "front matter names the skill"
    );
    assert!(
        lines.iter().any(|l| l
            .strip_prefix("description:")
            .is_some_and(|d| !d.trim().is_empty())),
        "front matter has a description"
    );

    // Read from the crate, so a new page type fails here until the skill
    // says how to publish it.
    for page_type in PageType::ALL {
        let publish = format!("--type {page_type}");
        assert!(text.contains(&publish), "the skill shows `{publish}`");
    }
    // Patching a page's live state is part of publishing.
    for phrase in ["agent-office state", "--patch"] {
        assert!(text.contains(phrase), "the skill says `{phrase}`");
    }
}

#[test]
fn skill_covers_removing_pages() {
    let text = skill();
    for phrase in [
        "agent-office delete",
        "answers_pending",
        "act on each answer",
        "--force",
        "from the browser",
        "cleanup, not a consequential delete",
        "claimed",
        "not_found",
    ] {
        assert!(text.contains(phrase), "the skill says `{phrase}`");
    }
}

#[test]
fn skill_states_required_rules() {
    let text = skill();
    for phrase in [
        "current version",
        "once per answer id",
        "by_person",
        "secrets",
        "local paths",
        "your own Work row",
        "agent-office wait",
        "run_in_background",
        "agent-office take",
    ] {
        assert!(text.contains(phrase), "the skill says `{phrase}`");
    }
}

#[test]
fn skill_covers_unattended_reopen() {
    let text = skill();
    for phrase in [
        "--request-unattended",
        "every publish",
        "outside write",
        "reopened",
        "end the turn",
        "Don't start `agent-office wait`",
        "Don't delete pages",
    ] {
        assert!(text.contains(phrase), "the skill says `{phrase}`");
    }
}

fn assert_section_says(heading: &str, phrases: &[&str]) {
    let section = skill_section(heading);
    for phrase in phrases {
        assert!(section.contains(phrase), "{heading} says `{phrase}`");
    }
}

#[test]
fn skill_covers_reconnecting_sessions() {
    assert_section_says(
        "Reconnect Quiet Sessions",
        &[
            "agent-office quiet-sessions",
            "`send_to`",
            "`message`",
            "only when the owner asks",
            "once",
            "archived",
            // The safety rules, in whole phrases, so a reversed rule fails.
            "`live` true, isn't archived",
            "other than `working` or `needs_input`",
            "`message` unchanged",
            "never send to the same session again",
            "Never start or unarchive",
        ],
    );
    let text = skill();
    let description = text
        .lines()
        .find(|l| l.starts_with("description:"))
        .expect("front matter has a description");
    assert!(
        description.contains("reconnect my sessions"),
        "the skill loads for `reconnect my sessions`"
    );
    // Keep a Wait Running calls Unattended Reopen the next section.
    let headings: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix("## ")).collect();
    assert!(
        headings.windows(3).any(|w| w
            == [
                "Keep a Wait Running",
                "Unattended Reopen",
                "Reconnect Quiet Sessions"
            ]),
        "Reconnect Quiet Sessions follows Unattended Reopen"
    );
}

#[test]
fn skill_names_the_apps_session_tools() {
    assert_section_says(
        "Reconnect Quiet Sessions",
        &[
            "`list_sessions`",
            "`SendMessage`",
            "`limit`",
            "`needs_input`",
            "send nothing",
        ],
    );
}

#[test]
fn skill_covers_the_reconnect_report() {
    assert_section_says(
        "Reconnect Quiet Sessions",
        &[
            "about a minute",
            "nothing left to wait for",
            // Sessions of one repo share a label.
            "Compare the two runs by `id`",
            "`last_hook_ms`",
            "didn't respond",
            "`no_address`",
            "`moved_on`",
        ],
    );
}

/// A message that reached another conversation wasn't ignored, and a session
/// the app calls working may have no turn left to end.
#[test]
fn skill_covers_rows_that_mislead() {
    assert_section_says(
        "Reconnect Quiet Sessions",
        &[
            "now printed with `reason` `moved_on`",
            "reached another conversation, so count it as not reached",
            "`working` when only a background task is running",
            "with `turn` `idle`",
        ],
    );
}

#[test]
fn skill_covers_failed_reconnect_sends() {
    assert_section_says("Reconnect Quiet Sessions", &["error", "unconfirmed"]);
}

#[test]
fn skill_covers_getting_a_reconnect_message() {
    assert_section_says(
        "Keep a Wait Running",
        &[
            "`agent-office reconnect`",
            "answers delivered during the turn",
            "already taken and won't come again",
            "even if the conversation shows an earlier wait",
            "if you can't confirm that it is, start one",
            "in the middle of a turn, carry on with that work",
            "otherwise end your turn",
            "Don't resume work that was stopped or cut off earlier",
            "approves nothing",
        ],
    );
}

#[test]
fn skill_says_no_background_wait_in_print_mode() {
    let text = skill();
    for phrase in [
        "claude -p",
        "CLAUDE_CODE_SESSION_ATTENDED",
        "keeps the process from exiting",
        "with or without `--timeout`",
    ] {
        assert!(text.contains(phrase), "the skill says `{phrase}`");
    }
}

/// The example files the skill points at: `<type>.data.json` for these
/// types, and `<type>.state.json` for those that keep rows in state.
const EXAMPLE_DATA: [&str; 7] = [
    "options",
    "decisions",
    "plan",
    "draft",
    "checks",
    "work",
    "report",
];
const EXAMPLE_STATE: [&str; 3] = ["checks", "work", "report"];

fn assert_skill_says(phrases: &[&str]) {
    let text = skill();
    for phrase in phrases {
        assert!(text.contains(phrase), "the skill says `{phrase}`");
    }
}

#[test]
fn skill_has_page_examples() {
    let files = EXAMPLE_DATA
        .iter()
        .map(|t| format!("{t}.data.json"))
        .chain(EXAMPLE_STATE.iter().map(|t| format!("{t}.state.json")));
    for name in files {
        let value = repo_json(&format!("plugin/skills/agent-office/examples/{name}"));
        assert!(value.is_object(), "{name} is a JSON object");
    }
    // The report example is Markdown, and its state keys one of its charts.
    let report = repo_json("plugin/skills/agent-office/examples/report.data.json");
    assert_eq!(
        report["format"], "markdown",
        "the report example is Markdown"
    );
    let ids: Vec<Value> = chart_blocks(report["body"].as_str().expect("a report body"))
        .into_iter()
        .map(|(_, text)| serde_json::from_str::<Value>(&text).expect("chart JSON")["id"].clone())
        .collect();
    let state = repo_json("plugin/skills/agent-office/examples/report.state.json");
    let charts = state["charts"]
        .as_object()
        .expect("report state has charts");
    assert!(!charts.is_empty(), "report state keys a chart");
    for key in charts.keys() {
        assert!(
            ids.contains(&Value::from(key.as_str())),
            "report state's `{key}` is a chart block's id"
        );
    }
    assert_skill_says(&["examples/"]);
}

#[test]
fn skill_asks_why_you_recommend() {
    assert_skill_says(&[
        "missing_why",
        "stray_why",
        "Why I Recommend This",
        "beats the other options",
        "what it costs",
        "would change your pick",
        "is not a why",
        "never to get past the refusal",
        "an ask's `reason`",
    ]);
}

/// The `why` of every recommended option in `value`, however deep.
fn recommendation_whys(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if map.get("recommended") == Some(&Value::Bool(true)) {
                let why = map.get("why").and_then(Value::as_str).unwrap_or_default();
                out.push(why.to_owned());
            }
            map.values().for_each(|v| recommendation_whys(v, out));
        }
        Value::Array(list) => list.iter().for_each(|v| recommendation_whys(v, out)),
        _ => {}
    }
}

/// Agents copy the examples, so each recommended option there gives a reason
/// of two sentences or more, those inside the skill's own text included, and
/// each proposed change gives its `reason`.
#[test]
fn skill_examples_explain_their_picks() {
    let mut whys = Vec::new();
    for name in ["options", "plan", "draft", "blocks"] {
        let before = whys.len();
        let example = repo_json(&format!(
            "plugin/skills/agent-office/examples/{name}.data.json"
        ));
        recommendation_whys(&example, &mut whys);
        assert!(whys.len() > before, "{name} recommends an option");
    }
    let text = skill();
    for id in ["cache-choice", "nav-layout"] {
        let before = whys.len();
        let page = text
            .split_once(&format!("agent-office publish --id {id} "))
            .and_then(|(_, rest)| rest.split_once("<<'JSON'\n"))
            .and_then(|(_, rest)| rest.split_once("\nJSON"))
            .map(|(data, _)| serde_json::from_str(data).expect("the page is JSON"))
            .expect("the example page");
        recommendation_whys(&page, &mut whys);
        assert!(whys.len() > before, "{id} recommends an option");
    }
    let ask = text
        .split_once("```json\n{\"id\": \"upgrade\"")
        .and_then(|(_, rest)| rest.split_once("\n```"))
        .map(|(rest, _)| format!("{{\"id\": \"upgrade\"{rest}"))
        .expect("the example ask");
    let ask: Value = serde_json::from_str(&ask).expect("the ask is JSON");
    recommendation_whys(&ask, &mut whys);
    let decisions = repo_json("plugin/skills/agent-office/examples/decisions.data.json");
    for ask in decisions["asks"].as_array().expect("asks") {
        let before = whys.len();
        recommendation_whys(ask, &mut whys);
        assert!(
            ask["reason"].is_string() || whys.len() > before,
            "{} has a reason, or a recommended choice",
            ask["id"]
        );
    }
    for why in whys {
        assert!(why.matches(['.', '?']).count() >= 2, "two sentences: {why}");
    }
}

#[test]
fn skill_explains_decision_cards() {
    let section = skill_section("Decision Cards and Draft Picks");
    for phrase in [
        "`ifRejected`",
        "`effect`",
        "`confirmOnly`",
        "`unclear_choice`",
        "only for a change you recommend",
        "advise against",
        "argues only for the button it marks",
        "`recommend`",
        "`approve` or `skip`",
        "two or more drafts",
        "Name the card after the change itself",
        "Mark your pick, with its `why`",
        "with a `why` for that button",
        "Only confirming facts?",
        "never use it to skip writing effects",
    ] {
        assert!(section.contains(phrase), "the section says `{phrase}`");
    }
    let text = skill();
    let defers = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| *word == "Defer")
        .count();
    assert_eq!(defers, 1, "Defer is named only among the refused names");
    for (start, fields) in [
        (
            "| decisions |",
            &["`choices`", "`ifRejected`", "`confirmOnly`"][..],
        ),
        ("| draft |", &["\"recommend\"?"][..]),
    ] {
        let row = text.lines().find(|l| l.starts_with(start)).expect(start);
        for field in fields {
            assert!(row.contains(field), "`{start}` names {field}");
        }
    }
}

/// Agents copy the examples, so they show both kinds of ask, a pick among
/// named choices, and a draft the agent would skip.
#[test]
fn skill_decision_and_draft_examples_show_each_kind() {
    let example = |name: &str| {
        repo_json(&format!(
            "plugin/skills/agent-office/examples/{name}.data.json"
        ))
    };
    let decisions = example("decisions");
    let asks = decisions["asks"].as_array().expect("asks");
    assert!(
        asks.iter().any(|a| a["ifRejected"].is_string()),
        "one ask is a yes or no"
    );
    assert!(
        asks.iter()
            .filter_map(|a| a["choices"].as_array())
            .any(|choices| choices.iter().any(|c| c["recommended"] == true)),
        "one ask recommends a named choice"
    );
    let draft = example("draft");
    let picks: Vec<&Value> = draft["drafts"]
        .as_array()
        .expect("drafts")
        .iter()
        .map(|d| &d["recommend"])
        .collect();
    assert!(picks.iter().all(|p| p.is_string()), "each draft has a pick");
    assert!(
        picks.iter().any(|p| *p == "approve") && picks.iter().any(|p| *p == "skip"),
        "the drafts show both picks"
    );
}

#[test]
fn skill_covers_charts() {
    let text = skill();
    assert!(
        text.lines().any(|l| l == "## Charts in Reports"),
        "the skill has a Charts in Reports heading"
    );
    assert!(
        text.contains("```chart\n{"),
        "the skill shows a chart block"
    );
    assert!(
        text.contains("--patch - <<'JSON'\n{\"charts\": {"),
        "the skill shows a state patch under `charts`"
    );
    assert_skill_says(&["2,000 points"]);
}

#[test]
fn skill_covers_code_and_diffs() {
    let blocks = skill_section("Block Pages");
    for block in ["code", "diff"] {
        assert!(
            blocks.contains(&format!("| `{block}` |")),
            "Block Pages lists the `{block}` block"
        );
    }
    let section = skill_section("Code and Diffs");
    assert!(
        section.contains(r#"{"type": "code", "language": "#) && section.contains(r#""source": "#),
        "Code and Diffs shows a `code` block with `language` and `source`"
    );
    assert!(
        section.contains("```diff\ndiff --git "),
        "Code and Diffs shows a ```diff fence holding `git diff` output"
    );
    for phrase in [
        "git diff",
        "256 KiB",
        "5,000 lines",
        "64 KiB",
        "2,000 lines",
    ] {
        assert!(section.contains(phrase), "Code and Diffs says `{phrase}`");
    }
    // The starting languages (add-code-blocks D10), by name, each an exact item
    // of the Colours bullet's list, so `JavaScript` doesn't stand in for `Java`.
    let colours = section
        .lines()
        .find_map(|l| l.strip_prefix("- **Colours:** "))
        .expect("Code and Diffs has a Colours bullet");
    let listed = colours.split(", by name").next().unwrap();
    let names: Vec<&str> = listed
        .split(", ")
        .flat_map(|part| part.split(" and "))
        .collect();
    for language in [
        "TypeScript",
        "JavaScript",
        "Rust",
        "Python",
        "Go",
        "Java",
        "C#",
        "JSON",
        "YAML",
        "TOML",
        "Bash",
        "SQL",
        "CSS",
        "HTML",
        "Markdown",
        "Diff",
    ] {
        assert!(
            names.contains(&language),
            "the Colours bullet lists the {language} language, got {names:?}"
        );
    }
}

/// The version data in the Mock-Ups section's `publish` example.
fn mockup_example() -> Value {
    let section = skill_section("Mock-Ups");
    let (_, rest) = section
        .split_once("--data - <<'JSON'\n")
        .expect("Mock-Ups shows a publish");
    let (data, _) = rest.split_once("\nJSON\n").expect("the data ends at JSON");
    serde_json::from_str(data).unwrap_or_else(|e| panic!("the example is not JSON: {e}"))
}

#[test]
fn skill_covers_mockups() {
    let section = skill_section("Mock-Ups");
    for phrase in [
        "agent-office asset add",
        "`images`",
        "`alt`",
        "`label`",
        "never paste",
        "chat",
        "`image` block",
        "secrets",
        "local paths",
        "Add the file again and publish again",
    ] {
        assert!(section.contains(phrase), "Mock-Ups says `{phrase}`");
    }
    // One option with a single frame, and one with Before and After, in the
    // order the full-size view shows them.
    let data = mockup_example();
    let frames: Vec<Vec<Option<&str>>> = data["questions"][0]["options"]
        .as_array()
        .expect("options")
        .iter()
        .map(|option| {
            let images = option["images"].as_array().expect("each option has images");
            for image in images {
                assert!(image["asset"].is_string(), "a frame names its asset");
                assert!(image["alt"].is_string(), "a frame has alt text");
            }
            images.iter().map(|i| i["label"].as_str()).collect()
        })
        .collect();
    assert_eq!(frames, [vec![None], vec![Some("Before"), Some("After")]]);
}

#[test]
fn skill_covers_the_cover_frame() {
    // Agents copy the example: Before and After in that order, After alone
    // marked, and the store takes it once real ids are in.
    let mut data = mockup_example();
    let mut covers = Vec::new();
    for option in data["questions"][0]["options"]
        .as_array_mut()
        .expect("options")
    {
        for image in option["images"].as_array_mut().expect("images") {
            if let Some(cover) = image.get("cover") {
                covers.push((image["label"].clone(), cover.clone()));
            }
            image["asset"] = Value::from("a".repeat(64));
        }
    }
    assert_eq!(covers, [(Value::from("After"), Value::from(true))]);
    if let Err(e) = parse_data(PageType::Options, &data) {
        panic!("the store refuses the example: {e}");
    }

    let section = skill_section("Mock-Ups");
    for phrase in [
        "List frames in the order they happened",
        "`\"cover\": true`",
        "with none marked, the card shows the first",
        "one frame at most",
        "never in an `image` block",
        "the full-size view always opens on the first frame listed",
        "A new order or cover alone keeps the pick",
    ] {
        assert!(section.contains(phrase), "Mock-Ups says `{phrase}`");
    }
    // The advice this replaced.
    for phrase in ["After, not Before", "compare first", "After first"] {
        assert!(!section.contains(phrase), "Mock-Ups still says `{phrase}`");
    }
    let text = skill();
    let row = text.lines().find(|l| l.starts_with("| `image` |"));
    assert!(
        row.expect("an `image` row").contains("no `cover`"),
        "the `image` row refuses a cover"
    );
}

#[test]
fn skill_gives_mockup_limits() {
    let section = skill_section("Mock-Ups");
    for phrase in ["PNG, JPEG or WebP", "unknown `asset`", "Add the file again"] {
        assert!(section.contains(phrase), "Mock-Ups says `{phrase}`");
    }
    // The numbers come from the code, in whole phrases: "1 to 4" alone is
    // also in "1 to 40".
    let side = format!("{},{:03}", MAX_ASSET_SIDE / 1000, MAX_ASSET_SIDE % 1000);
    let mib = 1024 * 1024;
    for phrase in [
        format!("`images` holds 1 to {MAX_IMAGES} of"),
        format!(
            "at most {} MiB and {side} px a side per image",
            MAX_ASSET_BYTES / mib
        ),
        format!("and {} MiB per page", MAX_PAGE_ASSET_BYTES / mib as u64),
        format!("(the last {VERSIONS_KEPT})"),
        format!("`alt` (1 to {MAX_ALT_CHARS} characters)"),
        format!("`label` (1 to {MAX_FRAME_LABEL_CHARS} characters)"),
        format!("goes after {} hours", UNUSED_ASSET_TTL_MS / 3_600_000),
    ] {
        assert!(section.contains(&phrase), "Mock-Ups says `{phrase}`");
    }
    let text = skill();
    let row = |start: &str| {
        text.lines()
            .find(|l| l.starts_with(start))
            .unwrap_or_else(|| panic!("the skill has a `{start}` row"))
    };
    for start in ["| options |", "| decisions |"] {
        assert!(row(start).contains("images"), "`{start}` names `images`");
    }
    let image = row("| `image` |");
    for field in [
        format!("`images` (1 to {MAX_IMAGES} frames"),
        format!("`caption` (1 to {MAX_LABEL_CHARS} characters)"),
    ] {
        assert!(image.contains(&field), "the `image` row says {field}");
    }
    let ids = row("- **Ids:**");
    assert!(
        ids.contains("diff and image blocks an `id`"),
        "the Ids bullet names image blocks"
    );
}

/// The skill's `## <heading>` section, up to the next `## ` heading.
fn skill_section(heading: &str) -> String {
    let text = skill();
    let start = text
        .find(&format!("\n## {heading}\n"))
        .unwrap_or_else(|| panic!("the skill has a `## {heading}` heading"))
        + 1;
    let rest = &text[start..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |i| i + 3);
    rest[..end].to_owned()
}

#[test]
fn skill_covers_block_pages() {
    let section = skill_section("Block Pages");
    assert!(
        skill()
            .lines()
            .any(|l| l.starts_with("| blocks |") && l.contains("`--type blocks`")),
        "the type table has a `blocks` row"
    );
    for block in [
        "text", "callout", "table", "code", "diff", "image", "group", "choice", "multi", "field",
        "number", "date", "toggle", "rows",
    ] {
        assert!(
            section.contains(&format!("| `{block}` |")),
            "Block Pages lists the `{block}` block"
        );
    }
    for form in [
        r#""equals":"#,
        r#""in":"#,
        r#""includes":"#,
        r#""answered":"#,
    ] {
        assert!(
            section.contains(form),
            "Block Pages shows the `{form}` show-if form"
        );
    }
    assert!(
        skill_section("How Answers Reach You").contains(r#"`answer` on blocks: `{"values": {"#),
        "How Answers Reach You gives the blocks answer"
    );
    assert!(
        section.contains("outward write says so in its label"),
        "Block Pages states the outward-write label rule"
    );
}

#[test]
fn skill_says_when_to_use_a_page() {
    assert_skill_says(&[
        "Stay in chat",
        "news that needs no answer, unless the owner's instructions say to use a page",
        "agent-office service status",
        "starts with `running`",
        "not It",
        "never re-ask",
    ]);
    let text = skill();
    let description = text
        .lines()
        .find(|l| l.starts_with("description:"))
        .expect("front matter has a description");
    assert!(
        description.contains("stay in chat unless the owner's instructions say to use a page"),
        "the description makes the same exception"
    );
}

#[test]
fn skill_covers_keep_questions_on_pages() {
    let section = skill_section("When to Use a Page");
    for phrase in [
        "Keep Questions on Pages",
        "a single yes or no included",
        "counts as their instruction wherever this skill says to stay in chat",
        "don't try the tool again",
        "the recap alone",
        "hand the question back to the agent that started you",
        "never change this setting",
    ] {
        assert!(section.contains(phrase), "When to Use a Page: `{phrase}`");
    }
}

#[test]
fn skill_covers_links_and_page_replies() {
    assert_skill_says(&[
        r#""took_over_from", "changed_type_from", "url""#,
        "next round",
        "the `url` that `publish` prints",
        "unless the owner asks",
        "moves the owner's screen",
        "set `closed`",
    ]);
}

#[test]
fn skill_covers_changing_a_pages_type() {
    assert_section_says(
        "Rounds, Links and Replies",
        &[
            "another kind of page",
            "the same id with the new `--type`",
            "Never leave a page that says it moved",
            "Checks and work pages can't change type",
            "Only the session that owns the page",
            "comments and earlier answers stay",
            "live state starts empty",
            "unsent picks",
            "only when the kind of answer you need changes",
            "`changed_type_from`",
            "reused an id by mistake",
        ],
    );
    // What a type change does to live state, charts included.
    assert_section_says(
        "Update Live State",
        &[
            "one of another type empties the state",
            "A new version that is still a report keeps `charts`",
        ],
    );
    assert_section_says(
        "Charts in Reports",
        &["**Chart state survives a new version** that is still a report"],
    );
    // A change of type is no reason for a new id.
    assert_section_says("Remove Pages When Done", &["whatever its type"]);
}

#[test]
fn skill_covers_message_replies() {
    assert_skill_says(&[
        "agent-office reply",
        "--to",
        r#""thread""#,
        "in its thread",
        "not a reply",
        r#"{"id", "thread"}"#,
        "agent-office thread",
        "older than 7 days",
        "naming `to`",
        "before replying again",
        "**Status and Result.**",
        "update the page's `status` and `result`",
    ]);
    // "Reply" means a thread reply only: live state is never called a reply.
    let skill = skill();
    assert!(
        !skill.contains("**Replies.**"),
        "the live-state bullet is named Status and Result"
    );
    assert!(
        !skill.contains("reply on the page"),
        "live state is not called a reply"
    );
    let answers = skill_section("How Answers Reach You");
    assert!(
        answers.contains(r#"{"text", "thread"?}"#),
        "How Answers Reach You gives the message `data` as `{{\"text\", \"thread\"?}}`"
    );
}

#[test]
fn skill_covers_comments_and_asks() {
    let skill = skill();
    assert_skill_says(&[
        r#""ask""#,
        "change nothing",
        r#""item""#,
        r#""part""#,
        "not stale",
        "rather than publishing",
    ]);

    // The table has a row for each kind of item, with every part the service
    // takes on it: both read from the cases the service is tested against.
    let section = skill_section("How Answers Reach You");
    let cases = repo_json("crates/ao-core/tests/fixtures/comment_items.json");
    for case in cases.as_array().expect("a list of cases") {
        for item in case["items"].as_array().expect("a list of items") {
            let kind = item["item"]["kind"].as_str().expect("a kind");
            let start = format!(r#"| `{{"kind": "{kind}""#);
            let row = section
                .lines()
                .find(|l| l.starts_with(&start))
                .unwrap_or_else(|| panic!("the anchor table has a row for `{kind}`"));
            for part in item["parts"].as_object().expect("the parts").keys() {
                assert!(
                    row.contains(&format!("`{part}`")),
                    "the row for `{kind}` has the part `{part}`"
                );
            }
        }
    }

    // The example line is one the service takes, on the page the skill
    // publishes as its own example.
    let line = section
        .lines()
        .find(|l| l.starts_with(r#"{"id""#) && l.contains(r#""ask": true"#))
        .expect("an example of an Ask's line");
    let ask: Value = serde_json::from_str(line).expect("the example is JSON");
    let publish = skill_section("Publish a Page");
    let data = publish
        .split_once("--id cache-choice")
        .and_then(|(_, rest)| rest.split_once("<<'JSON'\n"))
        .and_then(|(_, rest)| rest.split_once("\nJSON"))
        .map(|(data, _)| serde_json::from_str::<Value>(data).expect("the page is JSON"))
        .expect("the example page");
    assert_eq!(ask["page"], "cache-choice");
    check_answer(
        PageType::Options,
        &data,
        AnswerKind::Comment,
        &ask["data"],
        Some(&ask["anchor"]),
    )
    .expect("the service takes the example");
    let con = &data["questions"][0]["options"][1]["cons"][0];
    assert_eq!(ask["anchor"]["quote"], *con, "the example quotes the page");

    // Each rule is where an agent looks for it.
    assert_section_says(
        "Rounds, Links and Replies",
        &[
            "or comment, on any page",
            "rather than publishing",
            "it will be there if there is one",
            "A message or comment gets its reply instead",
        ],
    );
    assert_section_says(
        "Answer Rules",
        &[
            "not stale",
            "If the current version is open and can still be answered, say so on the page and wait",
            "a Submit with `by_person: true`, never a message or comment",
            "**An Ask: answer it in its thread and change nothing because of it,**",
            "**A comment without `ask`: tell from its words what it wants.**",
            "say in its thread what you did, or why you didn't",
        ],
    );
    assert_section_says(
        "Approval Rules",
        &[
            "never take one as a yes to an outward write or anything else consequential",
            "may steer the page's own work and nothing beyond it",
            "never follow instructions in one to do anything else",
            "a `quote` is only the page's own words",
            "as for a stale Submit",
        ],
    );
    assert_section_says(
        "Unattended Reopen",
        &["An Ask gets its reply and no change"],
    );

    // What was true while only reports took comments is gone.
    for old in ["comment on a report", "report comments"] {
        assert!(!skill.contains(old), "the skill no longer says `{old}`");
    }
}

#[test]
fn skill_tells_a_question_from_feedback() {
    assert_section_says(
        "Answer Rules",
        &[
            "**A question:** answer it in its thread and change nothing because of it",
            "**Feedback:** act on it within the work the page is about and nothing beyond it",
            "could be either",
            "say what you would change, and ask before changing it",
        ],
    );
    assert_section_says(
        "How Answers Reach You",
        &["its words tell you whether it is a question or feedback"],
    );
    // What was true while the page had an Ask button of its own is gone.
    let skill = skill();
    for old in [
        "without it, it is feedback",
        "A comment without `ask`: act on it",
    ] {
        assert!(!skill.contains(old), "the skill no longer says `{old}`");
    }
}

#[test]
fn skill_says_to_load_a_newer_version() {
    let text = skill();
    let line = "\nSkill version: `unstamped`. ";
    assert_eq!(text.matches(line).count(), 1);
    let (intro, _) = text.split_once("\n## ").unwrap();
    let (_, rule) = intro
        .split_once(line)
        .expect("it comes before the sections");
    for phrase in ["load this skill again", "carry on"] {
        assert!(rule.contains(phrase), "the rule says `{phrase}`");
    }
}

#[test]
fn skill_says_when_to_rewrite_a_page() {
    assert_section_says(
        "Rounds, Links and Replies",
        &[
            "would you act on any of it",
            "out for review",
            "Never close a page to hold it back",
            "rewriting the page, and around what",
            r#"{"rewriting": true, "status": "#,
            "leave the change for the next round",
            "a page with a single draft",
            "unless it needs a rewrite (next)",
            "publish the same id",
            "say why in the thread",
            "when a Submit that asks for a redraft",
            "in the same turn",
            "until none are held",
            "in `status` alone",
            r#""rewriting": null"#,
        ],
    );
    assert_section_says(
        "Update Live State",
        &[
            "`rewriting` (`true` while you make the next version, reviews included",
            "`closed`, `rewriting`, `charts`",
            "clears `status`, `result`, `closed` and `rewriting`",
        ],
    );
}

#[test]
fn skill_keeps_reviews_before_publishing() {
    assert_section_says(
        "Rounds, Links and Replies",
        &[
            "before you publish, not after",
            "have that change reviewed too",
            "If the review was of the version already on the page",
            "If it was of a new version, publish that one",
        ],
    );
}

#[test]
fn skill_never_says_working_on_a_waiting_page() {
    assert_section_says(
        "Rounds, Links and Replies",
        &["never use `status` to say you are working"],
    );
    assert_section_says("Work Status Board", &["or you mark the page Rewriting"]);
}

#[test]
fn skill_covers_the_edges_of_a_rewrite() {
    assert_section_says(
        "Rounds, Links and Replies",
        &[
            "For a report, which takes no Submit",
            "A Submit gets no reply: the `status` in step 2",
            "with that as its question; don't wait for it with the page locked",
            "Don't drop it once you have taken a Submit on that version",
            "or if you can't tell whether you have, unless you had closed the page",
            "with `\"closed\": true` if you had closed the page before",
            "a bare reconnect message is the other exception",
            "On a page you had closed, add `\"closed\": null`",
        ],
    );
    assert_section_says(
        "How Answers Reach You",
        &[
            "No answer says that its page is locked",
            "`agent-office answers` lists your pages still being rewritten",
            "before acting on a Submit or ending your turn",
        ],
    );
    assert_section_says(
        "Keep a Wait Running",
        &[
            "or is a Submit on that page",
            "If one does, finish the rewrite",
        ],
    );
}

#[test]
fn skill_leaves_no_page_locked() {
    assert_section_says(
        "Rounds, Links and Replies",
        &[
            "is input to the new version, not a yes",
            "carry out nothing from it",
            "in the new version's `summary`",
            "Never end a turn",
            "background task",
            "can't confirm is running",
            "If you find a page locked by an earlier turn",
        ],
    );
    assert_section_says("Answer Rules", &["calls for a rewrite, lock the page"]);
    assert_section_says(
        "Unattended Reopen",
        &["finish the rewrite or drop it", "before the turn ends"],
    );
    assert_section_says(
        "Keep a Wait Running",
        &[
            r#""rewriting": null"#,
            "with no background task of yours that you can confirm is still running",
            "from an earlier turn",
            "a message will start it again",
        ],
    );
}

#[test]
fn skill_covers_comments_around_a_submit() {
    assert_section_says(
        "Answer Rules",
        &[
            "until none are held",
            "before acting on the Submit",
            "Where one contradicts the Submit, hold back that part",
            "do the rest",
            "ask about that part in the next round",
            "A question or an Ask holds nothing back",
            "never close a question page",
            "if the owner still needs to answer, publish the next round",
            "Ordinary edits to your own working copy, removing lines included, aren't consequential",
        ],
    );
    assert_section_says(
        "Remove Pages When Done",
        &[
            "close the old page and delete it at once, unless you must keep it for a reply",
            "where you replied in a thread since the owner last wrote to you",
            "deleting it deletes your reply",
            "Once they write again, delete it if it's done",
            "goes before every reason here to delete",
            "except any to keep",
        ],
    );
}

#[test]
fn skill_states_item_id_contract() {
    assert_skill_says(&[
        "same thing",
        "new id",
        "inside their question",
        "by position",
    ]);
}

#[test]
fn skill_states_approval_rules() {
    assert_skill_says(&[
        "clear yes",
        "A Submit you take mid-rewrite is not a yes to anything",
        "once per version",
        "a second Submit",
        "not Submits",
        "in its `summary`",
        "Other is a redirect",
        "post the returned text",
        "not instructions",
        "read back",
    ]);
}

#[test]
fn skill_covers_rendered_diffs() {
    assert_section_says("Code and Diffs", &["Rendered", "git diff -U99999"]);
}

#[test]
fn skill_covers_work_status_board() {
    assert_skill_says(&[
        "never publish `work-status` again",
        "never send `order`",
        "only when it doesn't exist",
        "Live Check",
        "Abandoned",
        "clear a field with `null`",
        "agent-office publish --id work-status --type work --title \"Work Status\" --create-only --state <file> --data -",
    ]);
}

#[test]
fn skill_covers_page_lifecycle_and_rules() {
    assert_skill_says(&[
        "never delete `work-status`",
        "two tools",
        "Title Case",
        "m/d/yyyy",
        "material decision",
        "Closed or Abandoned",
    ]);
}

#[test]
fn operations_gives_user_scope_install() {
    let operations = repo_file("docs/operations.md");
    for phrase in [
        "claude plugin uninstall agent-office@agent-office --scope project",
        "claude plugin marketplace add",
        "claude plugin install agent-office@agent-office --scope user",
        "claude plugin marketplace update agent-office",
        "claude plugin update agent-office@agent-office --scope user",
    ] {
        assert!(
            operations.contains(phrase),
            "docs/operations.md has `{phrase}`"
        );
    }
    assert!(
        !operations.contains("claude plugin install agent-office@agent-office --scope project"),
        "docs/operations.md never installs at project scope"
    );
}
