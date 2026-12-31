//! Codex's two plugins: the hooks one, which never changes, and the skill.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};

/// Each hook the plugin runs: Codex's event name, the `agent-office hook`
/// event, its timeout in seconds, and its limit on added context in tokens.
const HOOKS: [(&str, &str, u64, Option<u64>); 5] = [
    ("SessionStart", "session-start", 10, Some(5000)),
    ("UserPromptSubmit", "user-prompt-submit", 10, Some(5000)),
    ("PostToolUse", "post-tool-use", 10, Some(5000)),
    ("Stop", "stop", 10, None),
    ("Interrupt", "interrupt", 3, None),
];

/// Of every path and byte in the hooks plugin; see [`tree_hash`].
const HOOKS_PLUGIN_SHA256: &str =
    "883a9b392cfd399283d956fc96c6afcc617b79a1c1d495de10ae2f0237a6da87";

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
        if event == "PostToolUse" {
            group["matcher"] = "*".into();
        }
        assert_eq!(events[event], serde_json::json!([group]), "{event}");
    }
    assert_eq!(file.as_object().unwrap().len(), 1, "nothing but `hooks`");
}

/// The owner trusts this plugin's hooks once, and Codex drops that trust when
/// any byte of the plugin changes.
#[test]
fn codex_hooks_plugin_never_changes() {
    let plugin = repo("codex/hooks-plugin");
    assert_eq!(
        files(&plugin),
        [".codex-plugin/plugin.json", "hooks/hooks.json"]
    );
    let manifest = json(&plugin.join(".codex-plugin/plugin.json"));
    assert_eq!(manifest["name"], "agent-office-hooks");
    assert_eq!(manifest["version"], "1.0.0");
    assert_eq!(
        tree_hash(&plugin),
        HOOKS_PLUGIN_SHA256,
        "the hooks plugin changed. Once a release has carried it, any change to it stops \
         answers reaching every Codex session until the owner trusts the hooks again, and \
         nothing in Codex says why. Undo it, unless the owner has agreed to that"
    );
}
