//! The owner's on or off settings, each off until the owner turns it on.
//!
//! The unattended setting has a table of its own. The store has no rule
//! about how it is turned on; the browser route that shows the native
//! confirmation is the only caller that turns it on.
//!
//! Keep Questions on Pages is a row of `settings`, a table keyed by name, so
//! another on or off setting needs only its own row.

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

    /// Whether Keep Questions on Pages is on.
    pub fn ask_on_pages(&self) -> Result<bool, Error> {
        read_named(&self.conn, ASK_ON_PAGES)
    }

    /// Turns Keep Questions on Pages on or off and returns the setting
    /// afterwards. A change records `now_ms` and sends one
    /// `AskOnPagesChanged`; asking for the state it is already in changes
    /// nothing and sends nothing.
    pub fn set_ask_on_pages(&self, on: bool, now_ms: i64) -> Result<bool, Error> {
        let tx = self.write_tx()?;
        if read_named(&tx, ASK_ON_PAGES)? == on {
            return Ok(on);
        }
        tx.execute(
            "UPDATE settings SET is_on = ?2, changed_ms = ?3 WHERE name = ?1",
            params![ASK_ON_PAGES, on, now_ms],
        )?;
        tx.emit(Event::AskOnPagesChanged { on });
        tx.commit()?;
        Ok(on)
    }
}

/// The `settings` row of Keep Questions on Pages.
const ASK_ON_PAGES: &str = "ask_on_pages";

/// Whether the setting `name` in `settings` is on.
fn read_named(conn: &rusqlite::Connection, name: &str) -> Result<bool, Error> {
    Ok(
        conn.query_row("SELECT is_on FROM settings WHERE name = ?1", [name], |r| {
            r.get(0)
        })?,
    )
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
