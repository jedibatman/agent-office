//! Self-update's setting and state: one row each.
//!
//! The store doesn't know the running version. Where it resolves a channel
//! that the owner hasn't picked, the caller says whether the running build
//! is a prerelease or dev build. Each write that changes a row sends one
//! `UpdateChanged` after it commits; a write that changes nothing sends
//! nothing.

use std::fmt;
use std::path::Path;
use std::str::FromStr;

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::answers::stored;
use crate::error::Error;
use crate::events::Event;
use crate::model::string_enum;
use crate::store::{Store, stored_json};

string_enum!(
    /// What the service does when a newer release is out.
    UpdateMode, "mode" {
        Off => "off",
        Notify => "notify",
        Auto => "auto",
    }
);

string_enum!(
    /// Which releases the service follows.
    UpdateChannel, "channel" {
        Stable => "stable",
        Prerelease => "prerelease",
    }
);

/// The setting as read. `channel` is resolved: until the owner picks one
/// (`channel_picked` false) it follows the running build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateSetting {
    pub mode: UpdateMode,
    pub channel: UpdateChannel,
    pub channel_picked: bool,
    pub changed_ms: i64,
}

/// Why the last check failed: a code and a one-line detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastError {
    pub code: String,
    pub detail: String,
}

/// The newest release the last good check found on the channel. `url` is
/// the release page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatestRelease {
    pub version: String,
    pub tag: String,
    pub url: String,
}

/// How the last install ended. `to` is the version asked for or else the
/// last one found, and `None` only when neither is known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastInstall {
    pub from: String,
    pub to: Option<String>,
    pub outcome: String,
    pub ms: i64,
}

/// An install under way in the service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installing {
    pub to: String,
    pub started_ms: i64,
}

/// The update state as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateState {
    pub last_check_ms: Option<i64>,
    pub last_error: Option<LastError>,
    pub latest: Option<LatestRelease>,
    /// The last version an "Update available" notice was posted for.
    pub notified_version: Option<String>,
    /// Versions set aside after a failed preflight, oldest first.
    pub skipped: Vec<String>,
    pub last_install: Option<LastInstall>,
    pub installing: Option<Installing>,
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    /// The channel's newest release; clears any earlier error.
    Found(LatestRelease),
    /// Nothing is published on the channel yet; clears the latest release
    /// and any earlier error.
    NoRelease,
    /// The check failed; what was last found is kept.
    Failed(LastError),
}

impl Store {
    /// The update setting, with the channel resolved for a prerelease or
    /// dev build (`prerelease_build`) or a stable one.
    pub fn update_setting(&self, prerelease_build: bool) -> Result<UpdateSetting, Error> {
        read_setting(&self.conn, prerelease_build)
    }

    /// Sets the mode, the channel or both, each only when given. Picking a
    /// channel stores it, even one equal to what the build resolves to, so
    /// it no longer follows the build. A change records `now_ms` and sends
    /// one `UpdateChanged`; asking for what is already stored changes
    /// nothing and sends nothing. When the channel in force changes, the
    /// release the old channel found is cleared in the same write, so it is
    /// never offered on the new one.
    pub fn set_update_setting(
        &self,
        mode: Option<UpdateMode>,
        channel: Option<UpdateChannel>,
        now_ms: i64,
        prerelease_build: bool,
    ) -> Result<UpdateSetting, Error> {
        let tx = self.write_tx()?;
        let (stored_mode, stored_channel, _) = read_stored_setting(&tx)?;
        let next_mode = mode.unwrap_or(stored_mode);
        let next_channel = channel.or(stored_channel);
        let before = read_setting(&tx, prerelease_build)?;
        if (next_mode, next_channel) == (stored_mode, stored_channel) {
            return Ok(before);
        }
        tx.execute(
            "UPDATE update_setting SET mode = ?1, channel = ?2, changed_ms = ?3 WHERE id = 1",
            params![
                next_mode.as_str(),
                next_channel.map(UpdateChannel::as_str),
                now_ms
            ],
        )?;
        let next = read_setting(&tx, prerelease_build)?;
        if next.channel != before.channel {
            let mut state = read_state(&tx)?;
            if state.latest.take().is_some() {
                write_state(&tx, &state)?;
            }
        }
        tx.emit(Event::UpdateChanged);
        tx.commit()?;
        Ok(next)
    }

    /// The update state as it stands.
    pub fn update_state(&self) -> Result<UpdateState, Error> {
        read_state(&self.conn)
    }

    /// Records a check made at `now_ms`.
    pub fn record_check(&self, outcome: CheckOutcome, now_ms: i64) -> Result<UpdateState, Error> {
        self.change_state(|state| {
            state.last_check_ms = Some(now_ms);
            match outcome {
                CheckOutcome::Found(latest) => {
                    state.latest = Some(latest);
                    state.last_error = None;
                }
                CheckOutcome::NoRelease => {
                    state.latest = None;
                    state.last_error = None;
                }
                CheckOutcome::Failed(error) => state.last_error = Some(error),
            }
        })
    }

    /// Sets `version` aside, so automatic installs skip it. A version
    /// already set aside changes nothing.
    pub fn add_skipped_version(&self, version: &str) -> Result<UpdateState, Error> {
        self.change_state(|state| {
            if !state.skipped.iter().any(|v| v == version) {
                state.skipped.push(version.to_string());
            }
        })
    }

    /// Notes that the notice for `version` was posted.
    pub fn set_notified_version(&self, version: &str) -> Result<UpdateState, Error> {
        self.change_state(|state| state.notified_version = Some(version.to_string()))
    }

    /// Marks an install under way.
    pub fn start_install(&self, installing: Installing) -> Result<UpdateState, Error> {
        self.change_state(|state| state.installing = Some(installing))
    }

    /// Ends an install: clears `installing` and records how it ended, in
    /// one write, so one `UpdateChanged`. Also records an install refused
    /// before `installing` was set.
    pub fn finish_install(&self, outcome: LastInstall) -> Result<UpdateState, Error> {
        self.change_state(|state| {
            state.installing = None;
            state.last_install = Some(outcome);
        })
    }

    /// [`Self::finish_install`], also setting `version` aside in the same
    /// write, for an automatic install whose swap failed or didn't take, so
    /// no automatic install tries it again.
    pub fn finish_install_setting_aside(
        &self,
        outcome: LastInstall,
        version: &str,
    ) -> Result<UpdateState, Error> {
        self.change_state(|state| {
            state.installing = None;
            state.last_install = Some(outcome);
            if !state.skipped.iter().any(|v| v == version) {
                state.skipped.push(version.to_string());
            }
        })
    }

    /// Clears `installing`, as every start does before anything reads the
    /// state. Nothing changes when it isn't set.
    pub fn clear_installing(&self) -> Result<UpdateState, Error> {
        self.change_state(|state| state.installing = None)
    }

    /// When the newest person-made answer was made. Agent-made answers
    /// don't count.
    pub fn last_person_answer_ms(&self) -> Result<Option<i64>, Error> {
        Ok(self.conn.query_row(
            "SELECT max(made_ms) FROM answers WHERE made_by_person = 1",
            [],
            |r| r.get(0),
        )?)
    }

    /// Writes a consistent copy of the database to `path` with `VACUUM
    /// INTO`, on the store's own connection, so no second connection opens
    /// the database. `path` must not exist yet; its folder must.
    pub fn vacuum_into(&self, path: &Path) -> Result<(), Error> {
        let path_str = path.to_str().ok_or_else(|| {
            Error::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "copy path is not UTF-8",
            ))
        })?;
        self.conn.execute("VACUUM INTO ?1", [path_str])?;
        std::fs::File::open(path)?.sync_all()?;
        Ok(())
    }

    /// Applies `change` to the state in one write transaction. When it
    /// changed something, the row is written and one `UpdateChanged` sent
    /// after the commit; otherwise nothing is written or sent.
    fn change_state(&self, change: impl FnOnce(&mut UpdateState)) -> Result<UpdateState, Error> {
        let tx = self.write_tx()?;
        let current = read_state(&tx)?;
        let mut next = current.clone();
        change(&mut next);
        if next == current {
            return Ok(current);
        }
        write_state(&tx, &next)?;
        tx.emit(Event::UpdateChanged);
        tx.commit()?;
        Ok(next)
    }
}

/// The setting as stored: the mode, the channel if picked, and when it last
/// changed.
fn read_stored_setting(
    conn: &rusqlite::Connection,
) -> Result<(UpdateMode, Option<UpdateChannel>, i64), Error> {
    let (mode, channel, changed_ms): (String, Option<String>, i64) = conn.query_row(
        "SELECT mode, channel, changed_ms FROM update_setting WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok((
        stored(&mode)?,
        channel.as_deref().map(stored).transpose()?,
        changed_ms,
    ))
}

fn read_setting(
    conn: &rusqlite::Connection,
    prerelease_build: bool,
) -> Result<UpdateSetting, Error> {
    let (mode, channel, changed_ms) = read_stored_setting(conn)?;
    let follows_build = if prerelease_build {
        UpdateChannel::Prerelease
    } else {
        UpdateChannel::Stable
    };
    Ok(UpdateSetting {
        mode,
        channel: channel.unwrap_or(follows_build),
        channel_picked: channel.is_some(),
        changed_ms,
    })
}

/// One `update_state` row as stored, before its JSON is parsed.
struct Row {
    last_check_ms: Option<i64>,
    error_code: Option<String>,
    error_detail: Option<String>,
    latest_version: Option<String>,
    latest_tag: Option<String>,
    latest_url: Option<String>,
    notified_version: Option<String>,
    skipped_json: String,
    last_install_json: Option<String>,
    installing_json: Option<String>,
}

fn read_state(conn: &rusqlite::Connection) -> Result<UpdateState, Error> {
    let row = conn
        .query_row(
            "SELECT last_check_ms, last_error_code, last_error_detail, latest_version,
                    latest_tag, latest_url, notified_version, skipped_json,
                    last_install_json, installing_json
               FROM update_state WHERE id = 1",
            [],
            |r| {
                Ok(Row {
                    last_check_ms: r.get(0)?,
                    error_code: r.get(1)?,
                    error_detail: r.get(2)?,
                    latest_version: r.get(3)?,
                    latest_tag: r.get(4)?,
                    latest_url: r.get(5)?,
                    notified_version: r.get(6)?,
                    skipped_json: r.get(7)?,
                    last_install_json: r.get(8)?,
                    installing_json: r.get(9)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| crate::answers::unreadable("the update state row is missing"))?;
    Ok(UpdateState {
        last_check_ms: row.last_check_ms,
        last_error: match (row.error_code, row.error_detail) {
            (Some(code), Some(detail)) => Some(LastError { code, detail }),
            _ => None,
        },
        latest: match (row.latest_version, row.latest_tag, row.latest_url) {
            (Some(version), Some(tag), Some(url)) => Some(LatestRelease { version, tag, url }),
            _ => None,
        },
        notified_version: row.notified_version,
        skipped: from_json(&row.skipped_json)?,
        last_install: row
            .last_install_json
            .as_deref()
            .map(from_json)
            .transpose()?,
        installing: row.installing_json.as_deref().map(from_json).transpose()?,
    })
}

fn write_state(conn: &rusqlite::Connection, state: &UpdateState) -> Result<(), Error> {
    let latest = state.latest.as_ref();
    let error = state.last_error.as_ref();
    conn.execute(
        "UPDATE update_state
            SET last_check_ms = ?1, last_error_code = ?2, last_error_detail = ?3,
                latest_version = ?4, latest_tag = ?5, latest_url = ?6, notified_version = ?7,
                skipped_json = ?8, last_install_json = ?9, installing_json = ?10
          WHERE id = 1",
        params![
            state.last_check_ms,
            error.map(|e| &e.code),
            error.map(|e| &e.detail),
            latest.map(|l| &l.version),
            latest.map(|l| &l.tag),
            latest.map(|l| &l.url),
            state.notified_version,
            to_json(&state.skipped)?,
            state.last_install.as_ref().map(to_json).transpose()?,
            state.installing.as_ref().map(to_json).transpose()?,
        ],
    )?;
    Ok(())
}

/// Parses a JSON column the store wrote earlier.
fn from_json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, Error> {
    serde_json::from_value(stored_json(text)?)
        .map_err(|_| crate::answers::unreadable("stored update state is unreadable"))
}

fn to_json<T: Serialize>(value: &T) -> Result<String, Error> {
    serde_json::to_string(value).map_err(|e| Error::Io(std::io::Error::other(e)))
}
