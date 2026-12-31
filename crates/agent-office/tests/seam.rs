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

/// The agent hosts' names, in lower case.
const HOST_NAMES: [&str; 2] = ["claude", "codex"];

/// Whether a line holds a host's name, in any case.
fn names_a_host(line: &str) -> bool {
    let line = line.to_lowercase();
    HOST_NAMES.iter().any(|name| line.contains(name))
}

/// No `.rs` file in the core crate or this crate names an agent host outside
/// `src/host/`, where the bindings live.
#[test]
fn no_host_terms_outside_the_binding() {
    assert!(names_a_host("// Claude Code's hooks"));
    assert!(names_a_host("let id = \"codex\";"));

    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let bindings = crates.join("agent-office/src/host");
    let mut found = Vec::new();
    for root in ["ao-core/src", "agent-office/src"] {
        for file in rust_files(&crates.join(root)) {
            if file.starts_with(&bindings) {
                continue;
            }
            let text = fs::read_to_string(&file).unwrap();
            for (n, line) in text.lines().enumerate() {
                if names_a_host(line) {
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

/// Whether a line names a host other than through its binding's module
/// (`claude_code`; `codex::` and `mod codex`) or its type (`ClaudeCode`,
/// `Codex`). The type `Codex` is also the product's name, so a bare one
/// passes only in code, between marks a type can stand between, as in
/// `&Codex]`. A line can't say whether it starts inside a string, so this
/// looks at the neighbours and not at the quotes.
fn names_host_outside_binding_paths(line: &str) -> bool {
    let line = line
        .replace("claude_code", "")
        .replace("ClaudeCode", "")
        .replace("codex::Codex", "")
        .replace("codex::", "")
        .replace("mod codex", "");
    let (code, comment) = line.split_once("//").unwrap_or((&line, ""));
    let is_type = |at: usize| {
        let before = code[..at].trim_end().chars().next_back();
        let after = code[at + "Codex".len()..].chars().next();
        before.is_none_or(|c| "&([{,:<=".contains(c)) && after.is_none_or(|c| ",)]};>:".contains(c))
    };
    code.match_indices("Codex").any(|(at, _)| !is_type(at))
        || names_a_host(&code.replace("Codex", ""))
        || names_a_host(comment)
}

/// The files directly in `src/host/` are the seam itself: they reach a
/// binding only through its module's paths and its type, and name a host no
/// other way.
#[test]
fn host_mod_names_the_binding_only_through_its_module() {
    for allowed in [
        "pub mod claude_code;",
        "    Arc::new(claude_code::ClaudeCode)",
        "pub mod codex;",
        "    Arc::new(codex::Codex)",
        "use codex::Codex; // see [`codex::Codex`]",
        "    &[&ClaudeCode, &Codex]",
    ] {
        assert!(!names_host_outside_binding_paths(allowed), "{allowed}");
    }
    for refused in [
        "/// Runs `claude --resume`.",
        "// Claude Code's hooks",
        "/// Runs `codex exec`.",
        "// Codex's hooks",
        "let id = \"codex\";",
        "    label: \"Open in Codex\",",
        "    \"say \\\"Open in Codex\\\" here\",",
        "     Codex opens it here\",",
    ] {
        assert!(names_host_outside_binding_paths(refused), "{refused}");
    }

    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/host");
    let mut files = 0;
    let mut found = Vec::new();
    for file in rust_files(&folder) {
        if file.parent() != Some(folder.as_path()) {
            continue;
        }
        files += 1;
        let name = file.file_name().unwrap().display().to_string();
        let text = fs::read_to_string(&file).unwrap();
        for (n, line) in text.lines().enumerate() {
            if names_host_outside_binding_paths(line) {
                found.push(format!("host/{name}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(files > 1, "only {files} files checked");
    assert!(
        found.is_empty(),
        "host terms in src/host/ outside binding paths:\n{}",
        found.join("\n")
    );
}
