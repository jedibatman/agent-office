//! The agent host seam: host terms stay in the binding.

use std::fs;
use std::path::{Path, PathBuf};

/// Every `.rs` file under `dir`, sorted.
fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("can't read {}: {e}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files.extend(rust_files(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    files
}

/// No `.rs` file in the core crate or this crate names Claude Code outside
/// `src/host/`, where the binding lives.
#[test]
#[ignore = "until the core and the runner are neutral (add-agent-host-seam task 3.5)"]
fn no_host_terms_outside_the_binding() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let binding = crates.join("agent-office/src/host");
    let mut found = Vec::new();
    for root in ["ao-core/src", "agent-office/src"] {
        for file in rust_files(&crates.join(root)) {
            if file.starts_with(&binding) {
                continue;
            }
            let text = fs::read_to_string(&file).unwrap();
            for (n, line) in text.lines().enumerate() {
                if line.to_lowercase().contains("claude") {
                    let name = file.strip_prefix(&crates).unwrap().display().to_string();
                    found.push(format!("{name}:{}: {}", n + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "host terms outside src/host/:\n{}",
        found.join("\n")
    );
}

/// Whether a line names Claude Code other than through the binding's
/// module (`claude_code`) or its type (`ClaudeCode`).
fn names_host_outside_binding_paths(line: &str) -> bool {
    line.replace("claude_code", "")
        .replace("ClaudeCode", "")
        .to_lowercase()
        .contains("claude")
}

/// `host/mod.rs` is the seam itself: it reaches the binding only through
/// `claude_code::` paths and `ClaudeCode`, and names the host no other way.
#[test]
fn host_mod_names_the_binding_only_through_its_module() {
    assert!(!names_host_outside_binding_paths("pub mod claude_code;"));
    assert!(!names_host_outside_binding_paths(
        "    Arc::new(claude_code::ClaudeCode)"
    ));
    assert!(names_host_outside_binding_paths(
        "/// Runs `claude --resume`."
    ));
    assert!(names_host_outside_binding_paths("// Claude Code's hooks"));

    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/host/mod.rs");
    let text = fs::read_to_string(&file).unwrap();
    let found: Vec<String> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| names_host_outside_binding_paths(line))
        .map(|(n, line)| format!("host/mod.rs:{}: {}", n + 1, line.trim()))
        .collect();
    assert!(
        found.is_empty(),
        "host terms in host/mod.rs outside claude_code paths:\n{}",
        found.join("\n")
    );
}
