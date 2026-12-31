//! How an idle Codex session is woken: `codex queue` puts one fixed message in
//! it from outside, and that starts a turn, in which the hooks deliver.

use tokio::process::Command;

use super::env::is_session_id;
use crate::host::{WakeTarget, program};
use crate::service::process::is_executable;

/// The one message every wake sends. It holds no answer, and names the
/// command for a turn whose hooks handed over nothing. What the agent then
/// does is in the skill, which quotes how it begins.
pub const MESSAGE: &str = "agent-office: answers are waiting for this session. If none came with \
    this message, run `agent-office take --host codex` and act on each.";

/// `codex queue --thread <session> --message <MESSAGE>`, argv only, with the
/// session's `PATH` and, for a records folder other than `~/.codex`,
/// `CODEX_HOME` (removed otherwise). The program is the target's, else the
/// first `codex` found (see [`program::find`]); without one it is held back
/// as `no_program`. `--thread` also takes a session's name, so an id that
/// isn't Codex's own is held back as `bad_session_id`.
pub fn wake_command(target: &WakeTarget<'_>) -> Result<Command, &'static str> {
    if !is_session_id(target.session.as_str()) {
        return Err("bad_session_id");
    }
    let program = match target.program {
        Some(program) => is_executable(program).then(|| program.to_owned()),
        None => program::find("codex", target.path_env, target.home),
    }
    .ok_or("no_program")?;
    let mut cmd = Command::new(program);
    cmd.args(["queue", "--thread", target.session.as_str()])
        .args(["--message", MESSAGE])
        .env("PATH", program::path(target.path_env, target.home));
    let usual = target.home.map(|home| home.join(".codex"));
    if usual.as_deref() == Some(target.records_dir) {
        cmd.env_remove("CODEX_HOME");
    } else {
        cmd.env("CODEX_HOME", target.records_dir);
    }
    Ok(cmd)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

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
        let codex = program(dir.path(), "bin");
        let session = SessionId(ID.into());
        let usual = home.join(".codex");
        let own_path = format!("{}:/usr/bin", dir.path().join("bin").display());
        let target = WakeTarget {
            session: &session,
            records_dir: &usual,
            path_env: Some(&own_path),
            home: Some(&home),
            program: None,
        };
        let (ran, args, envs) = parts(&target).unwrap();
        assert_eq!(Path::new(&ran), codex);
        let message = "agent-office: answers are waiting for this session. If none came with \
                       this message, run `agent-office take --host codex` and act on each.";
        assert_eq!(args, ["queue", "--thread", ID, "--message", message]);
        let path = |path: &str| ("PATH".to_owned(), Some(path.to_owned()));
        let unset = ("CODEX_HOME".to_owned(), None);
        assert_eq!(envs, [unset.clone(), path(&own_path)]);

        // Another records folder is named, and no `PATH` gets the usual one.
        let elsewhere = dir.path().join("elsewhere");
        let target = WakeTarget {
            records_dir: &elsewhere,
            path_env: None,
            program: Some(&codex),
            ..target
        };
        let (_, same_args, envs) = parts(&target).unwrap();
        assert_eq!(same_args, args);
        let records = Some(elsewhere.to_str().unwrap().to_owned());
        let usual_path = format!(
            "{}/.local/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin",
            home.display()
        );
        assert_eq!(
            envs,
            [("CODEX_HOME".to_owned(), records), path(&usual_path)]
        );
    }

    /// `--thread` also takes a session's name, so anything but an id could
    /// reach another session.
    #[test]
    fn wake_refuses_an_id_that_is_not_a_uuid() {
        let dir = tempfile::tempdir().unwrap();
        let codex = program(dir.path(), "bin");
        for id in ["my-session", "", "--help", &ID[1..]] {
            let session = SessionId(id.into());
            let target = WakeTarget {
                session: &session,
                records_dir: dir.path(),
                path_env: None,
                home: Some(dir.path()),
                program: Some(&codex),
            };
            assert_eq!(parts(&target).unwrap_err(), "bad_session_id", "{id:?}");
        }
    }

    #[test]
    fn codex_is_found_on_path_then_in_the_usual_places() {
        let dir = tempfile::tempdir().unwrap();
        let session = SessionId(ID.into());
        let found = |path_env: Option<&str>, program: Option<&Path>| {
            let target = WakeTarget {
                session: &session,
                records_dir: dir.path(),
                path_env,
                home: Some(dir.path()),
                program,
            };
            parts(&target).map(|(ran, ..)| PathBuf::from(ran))
        };
        let on_path = program(dir.path(), "bin");
        let usual = program(dir.path(), ".local/bin");
        let plain = dir.path().join("plain");
        fs::create_dir(&plain).unwrap();
        fs::write(plain.join("codex"), "").unwrap();
        // Neither a relative folder nor a file that can't be run counts.
        let path = format!(
            "bin:{}:{}",
            plain.display(),
            dir.path().join("bin").display()
        );
        assert_eq!(found(Some(&path), None), Ok(on_path));
        assert_eq!(found(Some("/nonexistent"), None), Ok(usual.clone()));
        assert_eq!(found(None, None), Ok(usual));
        // A test's stand-in is the only one tried.
        let missing = dir.path().join("missing");
        assert_eq!(found(Some(&path), Some(&missing)), Err("no_program"));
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
