//! Codex's two plugins, carried inside the binary.
//!
//! `service install` and the installed service's start write them to
//! `<home>/codex-plugins/`, with the marketplace the owner adds to Codex
//! once. The skill plugin carries the binary's version. The hooks plugin
//! never changes: the owner trusts its hooks once, and Codex drops that
//! trust when they change, without a word.

use std::borrow::Cow;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::host::plugin_files::{self, copy_embedded, make_dir, pretty, put};
use crate::host::skill::{self, PLUGIN, SKILL};
use crate::version::VERSION;

/// Codex's text for each marked part of the skill's source.
pub const PARTS: &str = include_str!("../../../../../codex/skill-parts.md");

/// The folder in the home holding the marketplace and both plugins.
pub const FOLDER: &str = "codex-plugins";
/// The marketplace's name. `agent-office` may already be one in Codex, from
/// before Codex had plugins of its own.
const MARKETPLACE: &str = "agent-office-codex";
/// Each plugin's name, which is also its folder's.
const HOOKS: &str = "agent-office-hooks";
const SKILLS: &str = "agent-office";
/// Where each plugin's manifest goes: at the root, the place OpenAI's guide
/// names first, and in the folder it keeps as a fallback.
const PORTABLE: &str = "plugin.json";
const MANIFEST: &str = ".codex-plugin/plugin.json";
/// The form of the manifest at the root.
const SCHEMA: &str = "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json";

/// The hooks plugin's three files. They are named one by one, so a stray
/// file beside them, such as a `.DS_Store`, can't get into a plugin that must
/// never change. The manifest at the root names the hooks file: without
/// that, Codex lists the plugin as enabled and runs none of its hooks.
const HOOKS_PORTABLE: &str = include_str!("../../../../../codex/hooks-plugin/plugin.json");
const HOOKS_MANIFEST: &str =
    include_str!("../../../../../codex/hooks-plugin/.codex-plugin/plugin.json");
const HOOKS_FILE: &str = include_str!("../../../../../codex/hooks-plugin/hooks/hooks.json");

/// The skill this build gives Codex, still `unstamped`: the source with
/// Codex's parts in place.
pub fn skill_text() -> io::Result<String> {
    skill::build(skill::source()?, Some(PARTS))
}

/// Writes `<home>/codex-plugins/` for this build, replacing any earlier
/// copy in one step. The folder and everything in it is owner-only.
pub fn write(home: &Path) -> io::Result<()> {
    plugin_files::write(home, FOLDER, build)
}

/// The version of the skill plugin installed in `home`. `None` when there
/// is none or its manifest names no version.
pub fn installed_version(home: &Path) -> Option<String> {
    plugin_files::version(&home.join(FOLDER).join(SKILLS).join(MANIFEST))
}

/// Removes every work folder [`write()`] left in `home`; see
/// [`plugin_files::remove_temps`].
pub fn remove_temps(home: &Path) -> io::Result<Vec<PathBuf>> {
    plugin_files::remove_temps(home, FOLDER)
}

/// Install's write step: [`write()`], with a failure as install's warning.
pub fn install_write(home: &Path) -> Result<(), String> {
    write(home).map_err(|e| {
        format!(
            "Codex's plugins could not be written to {} ({e}); the earlier copy, if any, was kept, and install went on",
            home.join(FOLDER).display()
        )
    })
}

/// Builds the marketplace folder at `root`, which must not exist.
fn build(root: &Path) -> io::Result<()> {
    let entry = |name: &str| {
        json!({
            "name": name,
            "source": {"source": "local", "path": format!("./{name}")},
            "policy": {"installation": "AVAILABLE", "authentication": "ON_INSTALL"},
            "category": "Productivity",
        })
    };
    let marketplace = json!({
        "name": MARKETPLACE,
        "interface": {"displayName": "Agent Office"},
        "plugins": [entry(HOOKS), entry(SKILLS)],
    });
    make_dir(root)?;
    make_dir(&root.join(".agents"))?;
    make_dir(&root.join(".agents/plugins"))?;
    put(
        &root.join(".agents/plugins/marketplace.json"),
        &pretty(&marketplace)?,
    )?;

    let hooks = root.join(HOOKS);
    for dir in ["", ".codex-plugin", "hooks"] {
        make_dir(&hooks.join(dir))?;
    }
    put(&hooks.join(PORTABLE), HOOKS_PORTABLE.as_bytes())?;
    put(&hooks.join(MANIFEST), HOOKS_MANIFEST.as_bytes())?;
    put(&hooks.join("hooks/hooks.json"), HOOKS_FILE.as_bytes())?;

    let plugin = root.join(SKILLS);
    for dir in ["", ".codex-plugin", "skills"] {
        make_dir(&plugin.join(dir))?;
    }
    let manifest = json!({
        "name": SKILLS,
        "version": VERSION,
        "description": "Publish agent-office pages for the owner to answer in the browser, and act on the answers: a skill for the page types and the answer rules.",
        "author": {"name": "jedibatman"},
        "skills": "./skills/",
    });
    put(&plugin.join(MANIFEST), &pretty(&manifest)?)?;
    let mut portable = manifest;
    if let Some(fields) = portable.as_object_mut() {
        fields.remove("skills");
    }
    portable["$schema"] = SCHEMA.into();
    put(&plugin.join(PORTABLE), &pretty(&portable)?)?;
    let skills = PLUGIN
        .get_dir("skills")
        .ok_or_else(|| io::Error::other("the skill is not embedded"))?;
    copy_embedded(skills, &plugin.join("skills"), &|path, bytes| {
        Ok(if path == Path::new(SKILL) {
            Cow::Owned(skill::stamp(&skill_text()?)?.into_bytes())
        } else {
            Cow::Borrowed(bytes)
        })
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::host::HostTools;
    use crate::host::codex::Codex;
    use crate::version::VERSION;

    /// Every file under `dir`, by its path.
    fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut out = BTreeMap::new();
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                out.extend(files(&path));
            } else {
                let bytes = fs::read(&path).unwrap();
                out.insert(path, bytes);
            }
        }
        out
    }

    #[test]
    fn codex_folder_is_swapped_in_one_step() {
        let home = tempfile::tempdir().unwrap();
        assert!(Codex.needs_write(home.path()), "a home without it gets it");
        write(home.path()).unwrap();
        let root = home.path().join("codex-plugins");
        let hooks = files(&root.join("agent-office-hooks"));
        assert_eq!(hooks.len(), 3);
        assert_eq!(installed_version(home.path()).as_deref(), Some(VERSION));
        assert!(!Codex.needs_write(home.path()));

        // An earlier build's copy: another version, and files this one
        // doesn't have.
        let manifest = root.join("agent-office/.codex-plugin/plugin.json");
        fs::write(&manifest, r#"{"name": "agent-office", "version": "0.0.1"}"#).unwrap();
        fs::write(root.join("agent-office/stale.txt"), b"old").unwrap();
        fs::write(root.join("stray.txt"), b"old").unwrap();
        assert!(Codex.needs_write(home.path()));

        // Someone reading all along finds a whole plugin every time. Only on
        // macOS: nothing else swaps in one step (`paths::rename_swap`).
        let done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let reader = scope.spawn(|| {
                while cfg!(target_os = "macos") && !done.load(Ordering::Relaxed) {
                    let hooks = root.join("agent-office-hooks/hooks/hooks.json");
                    assert_eq!(fs::read_to_string(hooks).unwrap(), HOOKS_FILE);
                }
            });
            for _ in 0..20 {
                write(home.path()).unwrap();
            }
            done.store(true, Ordering::Relaxed);
            reader
                .join()
                .expect("the folder was missing or half written");
        });
        assert!(!root.join("agent-office/stale.txt").exists());
        assert!(!root.join("stray.txt").exists());
        assert_eq!(installed_version(home.path()).as_deref(), Some(VERSION));
        assert_eq!(files(&root.join("agent-office-hooks")), hooks);
        let left: Vec<_> = fs::read_dir(home.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, ["codex-plugins"], "no work folder is left");
    }

    #[test]
    fn codex_folder_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        write(home.path()).unwrap();
        fn walk(path: &Path) {
            let meta = fs::metadata(path).unwrap();
            let mode = if meta.is_dir() { 0o700 } else { 0o600 };
            assert_eq!(meta.permissions().mode() & 0o777, mode, "{path:?}");
            if meta.is_dir() {
                for entry in fs::read_dir(path).unwrap() {
                    walk(&entry.unwrap().path());
                }
            }
        }
        walk(&home.path().join("codex-plugins"));
    }
}
