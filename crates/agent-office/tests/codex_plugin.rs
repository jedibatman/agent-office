//! Codex's two plugins: the hooks one, which never changes, and the skill.

use std::fs;
use std::path::{Path, PathBuf};

use agent_office::host::codex::plugin::{self, skill_text};
use agent_office::host::skill;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Each hook the plugin runs: Codex's event name, the `agent-office hook`
/// event, its timeout in seconds, and its limit on added context in tokens.
const HOOKS: [(&str, &str, u64, Option<u64>); 6] = [
    ("SessionStart", "session-start", 10, Some(5000)),
    ("UserPromptSubmit", "user-prompt-submit", 10, Some(5000)),
    ("PreToolUse", "pre-tool-use", 10, None),
    ("PostToolUse", "post-tool-use", 10, Some(5000)),
    ("Stop", "stop", 10, None),
    ("Interrupt", "interrupt", 3, None),
];

/// Of every path and byte in the hooks plugin; see [`tree_hash`].
const HOOKS_PLUGIN_SHA256: &str =
    "15d987c40dd1b6ed602c5a63b2eb1202c2450370e6f07db51a3962a3eda3f0f8";

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn json(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("can't read {path:?}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path:?} is not JSON: {e}"))
}

/// Every file under `dir`, by its path below it, sorted.
fn files(dir: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("can't read {dir:?}: {e}"));
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let rel = path.strip_prefix(root).unwrap();
                out.push(rel.to_str().unwrap().to_owned());
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// The SHA-256 of a folder: each file's path, length and bytes, in order.
fn tree_hash(dir: &Path) -> String {
    let mut hash = Sha256::new();
    for file in files(dir) {
        let bytes = fs::read(dir.join(&file)).unwrap();
        hash.update(format!("{file}\n{}\n", bytes.len()));
        hash.update(bytes);
    }
    let digest = hash.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn codex_hooks_file_names_host_and_limits() {
    let file = json(&repo("codex/hooks-plugin/hooks/hooks.json"));
    let events = file["hooks"].as_object().expect("a `hooks` object");
    assert_eq!(events.len(), HOOKS.len(), "{:?}", events.keys());
    for (event, arg, timeout, limit) in HOOKS {
        // The whole of each entry, so a field nobody meant to freeze fails.
        let mut hook = serde_json::json!({
            "type": "command",
            "command": format!("PATH=\"$PATH:$HOME/.local/bin\" agent-office hook --host codex {arg}"),
            "timeout": timeout,
        });
        if let Some(limit) = limit {
            hook["additionalContextLimit"] = limit.into();
        }
        let mut group = serde_json::json!({ "hooks": [hook] });
        match event {
            // Codex's question tools, and any it adds that begins the same;
            // the hook refuses only the ones it knows. Never a tool that
            // asks for a permission.
            "PreToolUse" => group["matcher"] = "^request_user_input".into(),
            "PostToolUse" => group["matcher"] = "*".into(),
            _ => {}
        }
        assert_eq!(events[event], serde_json::json!([group]), "{event}");
    }
    assert_eq!(file.as_object().unwrap().len(), 1, "nothing but `hooks`");
}

/// The manifest for a plugin's root that says what `manifest`, the one in
/// `.codex-plugin/`, says. Skills are found without being named there.
fn as_portable(manifest: &Value) -> Value {
    let mut portable = manifest.clone();
    portable.as_object_mut().unwrap().remove("skills");
    portable["$schema"] = "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json".into();
    portable
}

/// What this build writes, in a scratch home.
fn written() -> (tempfile::TempDir, PathBuf) {
    let home = tempfile::tempdir().unwrap();
    plugin::write(home.path()).unwrap();
    let root = home.path().join("codex-plugins");
    (home, root)
}

/// The owner trusts this plugin's hooks once, and Codex drops that trust when
/// they change.
#[test]
fn codex_hooks_plugin_never_changes() {
    let (_home, root) = written();
    let plugin = root.join("agent-office-hooks");
    assert_eq!(
        files(&plugin),
        [
            ".codex-plugin/plugin.json",
            "hooks/hooks.json",
            "plugin.json"
        ]
    );
    let manifest = json(&plugin.join(".codex-plugin/plugin.json"));
    assert_eq!(manifest["name"], "agent-office-hooks");
    assert_eq!(manifest["version"], "1.0.0");
    // With a manifest at the root, Codex runs only the hooks that one names,
    // and lists the plugin as enabled when it names none.
    let mut portable = as_portable(&manifest);
    portable["extensions"] = serde_json::json!({"com.openai": {"hooks": "./hooks/hooks.json"}});
    assert_eq!(json(&plugin.join("plugin.json")), portable);
    assert_eq!(
        tree_hash(&plugin),
        HOOKS_PLUGIN_SHA256,
        "the hooks plugin changed. Once a release has carried it, any change to it stops \
         answers reaching every Codex session until the owner trusts the hooks again, and \
         nothing in Codex says why. Undo it, unless the owner has agreed to that"
    );
}

#[test]
fn codex_skill_plugin_holds_the_skill_and_examples() {
    let (_home, root) = written();
    let plugin = root.join("agent-office");
    let manifest = json(&plugin.join(".codex-plugin/plugin.json"));
    assert_eq!(manifest["name"], "agent-office");
    assert_eq!(manifest["version"], agent_office::version::VERSION);
    assert_eq!(manifest["skills"], "./skills/");
    assert_eq!(json(&plugin.join("plugin.json")), as_portable(&manifest));

    let skill = plugin.join("skills/agent-office");
    let examples = repo("plugin/skills/agent-office/examples");
    let mut expected = vec!["SKILL.md".to_owned()];
    for file in files(&examples) {
        let of = |dir: &Path| fs::read(dir.join(&file)).unwrap();
        assert!(of(&skill.join("examples")) == of(&examples), "{file}");
        expected.push(format!("examples/{file}"));
    }
    assert_eq!(files(&skill), expected);
    assert_eq!(
        files(&plugin).len(),
        expected.len() + 2,
        "and the manifests"
    );
    assert_eq!(
        fs::read_to_string(skill.join("SKILL.md")).unwrap(),
        skill::stamp(&skill_text().unwrap()).unwrap()
    );
}

/// A marked text, read in another way than the build reads it: the text
/// between the parts, and each part's name, recorded hash and text.
struct Marked {
    shared: Vec<String>,
    parts: Vec<(String, String, String)>,
}

fn marked(text: &str) -> Marked {
    // A marker alone on its line takes the line with it.
    let mut joined = String::new();
    for line in text.split_inclusive('\n') {
        let alone = line.starts_with("<!-- ")
            && line.ends_with(" -->\n")
            && line.matches("<!-- ").count() == 1;
        joined.push_str(if alone { line.trim_end() } else { line });
    }
    let (marked, last) = joined.rsplit_once("<!-- /host -->").unwrap();
    let (mut shared, mut parts) = (Vec::new(), Vec::new());
    for piece in marked.split("<!-- /host -->") {
        let (before, rest) = piece.split_once("<!-- host:").unwrap();
        let (marker, part) = rest.split_once(" -->").unwrap();
        let (name, hash) = marker.split_once(' ').unwrap_or((marker, ""));
        shared.push(before.to_owned());
        parts.push((name.to_owned(), hash.to_owned(), part.to_owned()));
    }
    shared.push(last.to_owned());
    Marked { shared, parts }
}

fn source() -> String {
    fs::read_to_string(repo("plugin/skills/agent-office/SKILL.md")).unwrap()
}

fn codex_parts() -> String {
    fs::read_to_string(repo("codex/skill-parts.md")).unwrap()
}

/// The source's description line.
fn description(source: &str) -> &str {
    let mut lines = source.split_inclusive('\n');
    lines.find(|l| l.starts_with("description: ")).unwrap()
}

#[test]
fn codex_skill_differs_only_in_its_parts() {
    let source = source();
    let parts = marked(&codex_parts()).parts;
    let part = |name: &str| &parts.iter().find(|p| p.0 == name).unwrap().2;

    let Marked {
        shared,
        parts: places,
    } = marked(&source);
    let mut expected = String::new();
    for (i, text) in shared.iter().enumerate() {
        expected.push_str(text);
        if let Some((name, ..)) = places.get(i) {
            expected.push_str(part(name));
        }
    }
    let expected = expected.replacen(description(&source), part("description"), 1);
    let built = skill_text().unwrap();
    assert!(
        built == expected,
        "it isn't the source with its parts swapped"
    );
    assert_eq!(parts.len(), places.len() + 1, "and the description");
    assert!(!built.contains("<!--"));

    let stamped = skill::stamp(&built).unwrap();
    let digest = Sha256::digest(built.as_bytes());
    let version: String = digest[..4].iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(skill::version(&stamped), Some(version.as_str()));
    assert_eq!(stamped.replace(&version, "unstamped"), built);
}

#[test]
fn codex_skill_names_nothing_of_claude_code() {
    let mut texts = vec![("SKILL.md".to_owned(), skill_text().unwrap())];
    let examples = repo("plugin/skills/agent-office/examples");
    for file in files(&examples) {
        let text = fs::read_to_string(examples.join(&file)).unwrap();
        texts.push((file, text));
    }
    assert!(texts.len() > 5, "the examples are there");
    for (file, text) in texts {
        // Line ends count as spaces, so a phrase can't hide across two.
        let text = text.to_lowercase().replace('\n', " ");
        for term in [
            "claude",
            "run_in_background",
            "Bash tool",
            "agent-office wait",
            "background wait",
            "SendMessage",
            "list_sessions",
            "quiet-sessions",
            "agent-office reconnect",
            "Keep a Wait Running",
            "Unattended Reopen",
            "Reconnect Quiet Sessions",
            "reopened run",
            "reconnect message",
            "background review",
            "wait again",
            "wait running",
            "`wait`",
            "--request-unattended",
            "scratch folder",
            "question card",
            "wrap_up",
        ] {
            assert!(!text.contains(&term.to_lowercase()), "{file}: {term}");
        }
    }
}

#[test]
fn codex_skill_covers_waiting_and_waking() {
    let built = skill_text().unwrap();
    for words in [
        "\n## Between Turns\n",
        "end your turn",
        "Start nothing to listen",
        "`agent-office: answers are waiting`",
        "it approves nothing",
        "Work that was waiting for these answers is part of acting on them, so carry on with it",
        "Start nothing else",
        "don't resume work that the owner stopped",
        "come with the owner's next message",
        "**Some sessions are never woken:** one with `CODEX_HOME` set to a folder other than `~/.codex`, \
         and any on a Mac with no `codex` in `~/.local/bin`, `/opt/homebrew/bin` or `/usr/local/bin`.",
        "don't promise to be woken",
        "agent-office take > \"$f\"",
        "f=$(mktemp)",
        "`hooks_not_heard`",
        "Settings > Hooks",
        "`/hooks`",
        "`more_held`",
        "`answer_too_long`",
        "`--host codex`",
        // Keep Questions on Pages: what is refused, and what isn't checked.
        "**While Keep Questions on Pages is on, put every question to the owner on a page,**",
        "refuses `request_user_input` and `request_user_input_async`",
        "don't try the tool again",
        "**Not checked:**",
        "never change this setting",
    ] {
        assert!(built.contains(words), "{words}");
    }
}

#[test]
fn codex_skill_says_early_to_read_it_in_parts() {
    let built = skill_text().unwrap();
    let start = String::from_utf8_lossy(&built.as_bytes()[..4000]).into_owned();
    let parts = marked(&codex_parts()).parts;
    let (.., whole) = parts.iter().find(|p| p.0 == "reload").unwrap();
    assert!(start.contains(whole.as_str()), "the whole instruction");
    assert!(whole.contains("8,000 bytes"));
    assert!(whole.contains("to its last line"));
}

/// The parts whose recorded hash isn't that of the source's part, each with
/// the hash it has now.
fn stale_parts(source: &str, parts: &str) -> Vec<String> {
    let mut now = marked(source).parts;
    now.push((
        "description".into(),
        String::new(),
        description(source).into(),
    ));
    let mut stale = Vec::new();
    for (name, recorded, _) in marked(parts).parts {
        let (.., text) = now.iter().find(|p| p.0 == name).unwrap();
        let digest = Sha256::digest(text.as_bytes());
        let hash: String = digest[..4].iter().map(|b| format!("{b:02x}")).collect();
        if hash != recorded {
            stale.push(format!("{name} {hash}"));
        }
    }
    stale
}

#[test]
fn codex_parts_follow_their_source() {
    let (source, parts) = (source(), codex_parts());
    assert_eq!(
        stale_parts(&source, &parts),
        [""; 0],
        "Claude Code's text of these parts changed. Read each one again in \
         codex/skill-parts.md, change it there if Codex needs the change too, then record \
         the hash given here"
    );
    // One word changed, in a part and in the description.
    for (part, from, to) in [
        ("rewrite-wake", "in the same turn", "in that same turn"),
        ("description", "description: Publish", "description: Post"),
    ] {
        let edited = source.replacen(from, to, 1);
        assert_ne!(edited, source);
        let stale = stale_parts(&edited, &parts);
        assert_eq!(stale.len(), 1, "{stale:?}");
        let (name, hash) = stale[0].split_once(' ').unwrap();
        assert_eq!(name, part);
        assert!(!parts.contains(hash), "it names the new hash");
    }
}

/// The owner types these by hand, so the docs must hold them as they are.
#[test]
fn operations_gives_codex_install() {
    let operations = fs::read_to_string(repo("docs/operations.md")).unwrap();
    for phrase in [
        "codex plugin marketplace add",
        "codex plugin add agent-office-hooks@agent-office-codex",
        "codex plugin add agent-office@agent-office-codex",
        "codex plugin remove agent-office@agent-office\n",
        "`/hooks`",
        "Settings > Hooks",
    ] {
        assert!(operations.contains(phrase), "{phrase}");
    }
}
