//! The unattended setting: one row, off until the owner turns it on.
//!
//! The store has no rule about how it is turned on; the browser route that
//! shows the native confirmation is the only caller that turns it on.

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::events::Event;
use crate::store::Store;

/// The setting as stored. `on_ms` is when it was last turned on, kept while
/// it is off; answers made after it may start runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnattendedSetting {
    pub on: bool,
    pub on_ms: Option<i64>,
    pub changed_ms: i64,
}

impl Store {
    /// The setting as it stands.
    pub fn unattended_setting(&self) -> Result<UnattendedSetting, Error> {
        read(&self.conn)
    }

    /// Turns the setting on or off. Turning it on while off records `now_ms`
    /// as both the on time and the change time; turning it off keeps the on
    /// time. Asking for the state it is already in changes nothing and sends
    /// nothing. Each real change sends `SettingChanged`.
    pub fn set_unattended(&self, on: bool, now_ms: i64) -> Result<UnattendedSetting, Error> {
        let tx = self.write_tx()?;
        let current = read(&tx)?;
        if current.on == on {
            return Ok(current);
        }
        if on {
            tx.execute(
                "UPDATE unattended_setting SET is_on = 1, on_ms = ?1, changed_ms = ?1 WHERE id = 1",
                params![now_ms],
            )?;
        } else {
            tx.execute(
                "UPDATE unattended_setting SET is_on = 0, changed_ms = ?1 WHERE id = 1",
                params![now_ms],
            )?;
        }
        let next = read(&tx)?;
        tx.emit(Event::SettingChanged { unattended: on });
        tx.commit()?;
        Ok(next)
    }
}

fn read(conn: &rusqlite::Connection) -> Result<UnattendedSetting, Error> {
    Ok(conn.query_row(
        "SELECT is_on, on_ms, changed_ms FROM unattended_setting WHERE id = 1",
        [],
        |r| {
            Ok(UnattendedSetting {
                on: r.get(0)?,
                on_ms: r.get(1)?,
                changed_ms: r.get(2)?,
            })
        },
    )?)
}
