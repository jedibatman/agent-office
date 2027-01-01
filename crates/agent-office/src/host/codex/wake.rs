//! How an idle Codex session is woken: `codex queue` puts one fixed message in
//! it from outside, and that starts a turn, in which the hooks deliver.

use std::path::Path;

use tokio::process::Command;

use super::env::is_session_id;
use crate::host::{WakeTarget, program};

/// The one message every wake sends. It holds no answer, and names the
/// command for a turn whose hooks handed over nothing. What the agent then
/// does is in the skill, which quotes how it begins.
pub const MESSAGE: &str = "agent-office: answers are waiting for this session. If none came with \
    this message, run `agent-office take --host codex` and act on each.";

/// Whether a session's records are in `~/.codex`, the folder Codex uses when
/// nothing names another. The names are compared and nothing on disk is
/// looked at: a `..`, or a link somewhere else that leads there, isn't it,
/// while a doubled or trailing slash changes nothing. `~/.codex` may itself
/// be a link, since Codex would follow the same one.
pub fn in_usual_folder(records_dir: &Path, home: &Path) -> bool {
    records_dir == home.join(".codex")
}

/// `codex queue --thread <session> --message <MESSAGE>`, argv only, with the
/// first `codex` in the target's folders, else in the usual ones, and a fixed
/// `PATH`. Nothing a session reported chooses what runs, because the service
/// runs it outside any agent's sandbox, and any agent can report for any
/// session. That goes for the records folder too: Codex's settings there can
/// name programs. So `CODEX_HOME` is never set, and a session with another
/// folder is held back as `other_codex_home`. `--thread` also takes a
/// session's name, so an id that isn't Codex's own is held back as
/// `bad_session_id`; with no program found it is `no_program`.
pub fn wake_command(target: &WakeTarget<'_>) -> Result<Command, &'static str> {
    if !is_session_id(target.session.as_str()) {
        return Err("bad_session_id");
    }
    if !in_usual_folder(target.records_dir, target.home) {
        return Err("other_codex_home");
    }
    let home = Some(target.home);
    let program = match target.folders {
        Some(folders) => program::find_in("codex", folders),
        None => program::find_in("codex", &program::usual_folders(home)),
    };
    let mut cmd = Command::new(program.ok_or("no_program")?);
    cmd.args(["queue", "--thread", target.session.as_str()])
        .args(["--message", MESSAGE])
        .env("PATH", program::path(None, home))
        .env_remove("CODEX_HOME");
    Ok(cmd)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::PathBuf;

    use ao_core::model::SessionId;

    use super::*;

    const ID: &str = "01a2cdd4-fc70-7993-a345-ce9c25805c5d";

    /// An executable file `codex` in `<dir>/<folder>`.
    fn program(dir: &Path, folder: &str) -> PathBuf {
        let path = dir.join(folder).join("codex");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// The command's program, arguments and environment changes, as text; a
    /// variable with no value is taken away.
    type Parts = (String, Vec<String>, Vec<(String, Option<String>)>);

    fn parts(target: &WakeTarget<'_>) -> Result<Parts, &'static str> {
        let command = wake_command(target)?;
        let command = command.as_std();
        let text = |s: &OsStr| s.to_str().unwrap().to_owned();
        Ok((
            text(command.get_program()),
            command.get_args().map(text).collect(),
            (command
                .get_envs()
                .map(|(name, value)| (text(name), value.map(text))))
            .collect(),
        ))
    }

    #[test]
    fn wake_uses_exact_argv_and_env() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let codex = program(&home, ".local/bin");
        let session = SessionId(ID.into());
        let target = WakeTarget {
            session: &session,
            records_dir: &home.join(".codex"),
            home: &home,
            folders: None,
        };
        let (ran, args, envs) = parts(&target).unwrap();
        assert_eq!(Path::new(&ran), codex);
        let message = "agent-office: answers are waiting for this session. If none came with \
                       this message, run `agent-office take --host codex` and act on each.";
        assert_eq!(args, ["queue", "--thread", ID, "--message", message]);
        let path = format!(
            "{}/.local/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin",
            home.display()
        );
        let set = [
            ("CODEX_HOME".to_owned(), None),
            ("PATH".to_owned(), Some(path)),
        ];
        assert_eq!(envs, set);
    }

    /// `--thread` also takes a session's name, so anything but an id could
    /// reach another session.
    #[test]
    fn wake_refuses_an_id_that_is_not_a_uuid() {
        let dir = tempfile::tempdir().unwrap();
        program(dir.path(), ".local/bin");
        for id in ["my-session", "", "--help", &ID[1..]] {
            let session = SessionId(id.into());
            let target = WakeTarget {
                session: &session,
                records_dir: &dir.path().join(".codex"),
                home: dir.path(),
                folders: None,
            };
            assert_eq!(parts(&target).unwrap_err(), "bad_session_id", "{id:?}");
        }
    }

    /// Only the name counts, so what is on disk can't make another folder
    /// pass for `~/.codex`.
    #[test]
    fn wake_refuses_records_outside_the_usual_folder() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        program(&home, ".local/bin");
        // The owner's own link: `~/.codex` leads to another folder.
        let moved = dir.path().join("moved");
        fs::create_dir(&moved).unwrap();
        symlink(&moved, home.join(".codex")).unwrap();
        // Someone else's, which leads to `~/.codex`.
        let link = dir.path().join("link");
        symlink(home.join(".codex"), &link).unwrap();
        let session = SessionId(ID.into());
        let command = |records: &Path| {
            let target = WakeTarget {
                session: &session,
                records_dir: records,
                home: &home,
                folders: None,
            };
            parts(&target).map(|_| ())
        };
        let text = home.to_str().unwrap();
        for same in ["/.codex", "/.codex/", "//.codex", "/./.codex/."] {
            let records = format!("{text}{same}");
            assert_eq!(command(Path::new(&records)), Ok(()), "{same}");
        }
        for other in [
            "/.codex/..",
            "/.codex/../.codex",
            "/.codex/sub",
            "",
            "/.Codex",
        ] {
            let records = format!("{text}{other}");
            let refused = Err("other_codex_home");
            assert_eq!(command(Path::new(&records)), refused, "{other}");
        }
        for other in [
            moved.as_path(),
            &link,
            Path::new(".codex"),
            Path::new("~/.codex"),
        ] {
            assert_eq!(command(other), Err("other_codex_home"), "{other:?}");
        }
    }

    #[test]
    fn codex_is_found_in_the_given_folders_only() {
        let dir = tempfile::tempdir().unwrap();
        let session = SessionId(ID.into());
        let found = |folders: Option<&[PathBuf]>| {
            let target = WakeTarget {
                session: &session,
                records_dir: &dir.path().join(".codex"),
                home: dir.path(),
                folders,
            };
            parts(&target).map(|(ran, ..)| PathBuf::from(ran))
        };
        let usual = program(dir.path(), ".local/bin");
        let given = program(dir.path(), "bin");
        let plain = dir.path().join("plain");
        fs::create_dir(&plain).unwrap();
        fs::write(plain.join("codex"), "").unwrap();
        assert_eq!(found(None), Ok(usual));
        // Neither a relative folder, though it leads to a program, nor a
        // file that can't be run counts.
        let here = std::env::current_dir().unwrap();
        let mut relative: PathBuf = here.components().skip(1).map(|_| "..").collect();
        relative.push(dir.path().join("bin").strip_prefix("/").unwrap());
        assert!(relative.is_relative() && relative.join("codex").is_file());
        let folders = [relative, plain, dir.path().join("bin")];
        assert_eq!(found(Some(&folders)), Ok(given));
        assert_eq!(found(Some(&folders[..2])), Err("no_program"));
        assert_eq!(found(Some(&[])), Err("no_program"));
    }

    /// The skill tells the agent how the message begins.
    #[test]
    fn wake_message_begins_as_the_skill_says() {
        let skill = crate::host::codex::plugin::skill_text().unwrap();
        let begins = "agent-office: answers are waiting";
        assert!(skill.contains(&format!("a message that begins `{begins}`")));
        assert!(MESSAGE.starts_with(begins), "{MESSAGE}");
    }
}
