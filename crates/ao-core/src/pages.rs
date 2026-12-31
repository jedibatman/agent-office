//! Publishing pages, reading them, and patching their live state.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::answers::stored;
use crate::assets::{self, MAX_PAGE_ASSET_BYTES};
use crate::error::{Error, TypeChangeRefusal};
use crate::events::Event;
use crate::model::{
    AnswerStatus, DeleteBy, Deleted, HostId, PageId, PagePreview, PageSummary, PageType, PageView,
    Previews, SessionId,
};
use crate::shapes::{self, MAX_TITLE_CHARS};
use crate::store::{Store, WriteTx, now_ms, stored_json};

/// How many versions of a page are kept; older ones are pruned on publish.
pub const VERSIONS_KEPT: u32 = 10;

/// State keys a new version of a question page or report clears, reopening
/// it and ending a rewrite (rewriting-state-and-sent-threads D9). A version
/// of another type clears them all ([`empty_state`]).
const ROUND_KEYS: [&str; 4] = ["status", "result", "closed", "rewriting"];

#[derive(Debug, Clone)]
pub struct PublishInput {
    pub id: PageId,
    pub page_type: PageType,
    pub title: String,
    pub data: Value,
    /// Seeds the state when the page is created; ignored afterwards.
    pub state: Option<Value>,
    /// Refuse with `Exists` if the page already exists.
    pub create_only: bool,
    /// Record this version as the one the agent asks to run unattended.
    /// Without it, a publish clears any earlier request: each version asks
    /// anew.
    pub unattended_requested: bool,
    pub session: SessionId,
    /// The agent host the session runs in. Stored with the folder and the
    /// records folder, under one rule: only until the session's first
    /// signal (serve-several-agent-hosts D3).
    pub host: HostId,
    pub folder: PathBuf,
    /// Where the agent host keeps its records of the session.
    pub records_dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Published {
    pub id: PageId,
    pub version: u32,
    /// The previous owner, when this publish took the page over.
    pub took_over_from: Option<SessionId>,
    /// The page's previous type, when this publish changed it.
    pub changed_type_from: Option<PageType>,
}

impl Store {
    /// Publishes a new page or the next version of an existing one, all in
    /// one transaction; a refusal writes nothing. A new page starts at
    /// version 1, or, for an id that was deleted, at the version after its
    /// last one; publishing it clears the deleted record. An image that only
    /// the versions this prunes used goes with them.
    ///
    /// The owner may publish the next version as another type, which empties
    /// the page's state; [`check_type_change`] says when that is refused.
    pub fn publish(&self, input: PublishInput) -> Result<Published, Error> {
        let id = PageId::parse(input.id.as_str())?;
        if input.title.chars().count() > MAX_TITLE_CHARS {
            return Err(Error::InvalidData {
                path: "title".into(),
            });
        }
        SessionId::parse(input.session.as_str())?;
        let folder = path_text(&input.folder, "folder")?;
        let records_dir = path_text(&input.records_dir, "records_dir")?;
        let data_json = shapes::encode(&input.data)?;
        let data = shapes::parse_data(input.page_type, &input.data)
            .map_err(shapes::unclear_if_on_buttons)?;
        data.check_buttons()?;
        data.check_whys()?;
        let images = data.asset_refs();
        let seed_json = match &input.state {
            Some(state) => {
                let text = shapes::encode(state)?;
                shapes::parse_state(input.page_type, state)?;
                Some(text)
            }
            None => None,
        };

        let now = now_ms();
        let tx = self.write_tx()?;
        check_images_stored(&tx, &images)?;
        let existing: Option<(String, String, u32)> = tx
            .query_row(
                "SELECT type, session_id, current_version FROM pages WHERE id = ?1",
                [id.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        let (version, took_over_from, changed_type_from) = match existing {
            None => {
                // Owner decision 12/4/2026: a deleted id keeps counting, so
                // nothing aimed at the old page can land on the new one.
                let last_deleted: Option<u32> = tx
                    .query_row(
                        "SELECT last_version FROM deleted_pages WHERE id = ?1",
                        [id.as_str()],
                        |r| r.get(0),
                    )
                    .optional()?;
                let version = last_deleted.map_or(1, |last| last + 1);
                tx.execute("DELETE FROM deleted_pages WHERE id = ?1", [id.as_str()])?;
                tx.execute(
                    "INSERT INTO pages (id, type, title, session_id, current_version, created_ms,
                                        unattended_requested_version, updated_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?6)",
                    params![
                        id.as_str(),
                        input.page_type.as_str(),
                        input.title,
                        input.session.0,
                        version,
                        now,
                        input.unattended_requested.then_some(version),
                    ],
                )?;
                tx.execute(
                    "INSERT INTO page_state (page_id, state_json, revision) VALUES (?1, ?2, 1)",
                    params![id.as_str(), seed_json.as_deref().unwrap_or("{}")],
                )?;
                (version, None, None)
            }
            Some((page_type, owner, current)) => {
                if input.create_only {
                    return Err(Error::Exists);
                }
                let page_type: PageType = stored(&page_type)?;
                let changes_type = page_type != input.page_type;
                if changes_type {
                    check_type_change(page_type, input.page_type, owner == input.session.0)?;
                }
                // Owner decision 12/3/2026: no take-over while the owning
                // session has an open run. The owner may still republish.
                if owner != input.session.0 {
                    let run_open: bool = tx.query_row(
                        "SELECT EXISTS (SELECT 1 FROM runs
                                         WHERE session_id = ?1 AND ended_ms IS NULL)",
                        [&owner],
                        |r| r.get(0),
                    )?;
                    if run_open {
                        return Err(Error::RunOpen);
                    }
                }
                let version = current + 1;
                // Answers belong to a session through their page, so changing
                // the owner repoints held answers at once. Claimed answers keep
                // their claim token, so the old session's ack still works; if
                // the lease expires instead, they return to Held under the
                // new owner.
                tx.execute(
                    "UPDATE pages
                        SET title = ?2, session_id = ?3, current_version = ?4, type = ?7,
                            unattended_requested_version = CASE WHEN ?5 THEN ?4 ELSE NULL END,
                            updated_ms = ?6
                      WHERE id = ?1",
                    params![
                        id.as_str(),
                        input.title,
                        input.session.0,
                        version,
                        input.unattended_requested,
                        now,
                        input.page_type.as_str(),
                    ],
                )?;
                if owner != input.session.0 {
                    // The new owner was never woken for them, so they are due
                    // a wake again, a Claimed one once its lease expires.
                    tx.execute(
                        "UPDATE answers SET woken_ms = NULL
                          WHERE page_id = ?1 AND woken_ms IS NOT NULL",
                        [id.as_str()],
                    )?;
                }
                if changes_type {
                    empty_state(&tx, &id)?;
                } else if opens_rounds(input.page_type) {
                    reopen(&tx, &id)?;
                }
                let took_over = (owner != input.session.0).then_some(SessionId(owner));
                (version, took_over, changes_type.then_some(page_type))
            }
        };

        tx.execute(
            "INSERT INTO page_versions (page_id, version, type, data_json, created_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id.as_str(),
                version,
                input.page_type.as_str(),
                data_json,
                now
            ],
        )?;
        let used: BTreeSet<&str> = images.iter().map(|(_, asset)| *asset).collect();
        for asset in used {
            tx.execute(
                "INSERT INTO page_version_assets (page_id, version, sha256) VALUES (?1, ?2, ?3)",
                params![id.as_str(), version, asset],
            )?;
        }
        let last_pruned = i64::from(version) - i64::from(VERSIONS_KEPT);
        let pruned_images = assets::remove_uses(&tx, &id, last_pruned)?;
        tx.execute(
            "DELETE FROM page_versions WHERE page_id = ?1 AND version <= ?2",
            params![id.as_str(), last_pruned],
        )?;
        assets::drop_unused(&tx, &pruned_images)?;
        check_image_budget(&tx, &id)?;
        // Once a hook has reported the session's folder, only hooks move it:
        // a run resumes there, and a publish may come from a subfolder. The
        // host and the records folder go with it, since neither means
        // anything without the other.
        tx.execute(
            "INSERT INTO sessions (id, folder, records_dir, first_seen_ms, last_seen_ms, host)
             VALUES (?1, ?2, ?3, ?4, ?4, ?5)
             ON CONFLICT (id) DO UPDATE
                SET folder = CASE WHEN last_hook_ms IS NULL
                                  THEN excluded.folder ELSE folder END,
                    records_dir = CASE WHEN last_hook_ms IS NULL
                                      THEN excluded.records_dir ELSE records_dir END,
                    host = CASE WHEN last_hook_ms IS NULL
                                THEN excluded.host ELSE host END,
                    last_seen_ms = excluded.last_seen_ms",
            params![
                input.session.0,
                folder,
                records_dir,
                now,
                input.host.as_str()
            ],
        )?;
        let revision: i64 = tx.query_row(
            "SELECT revision FROM page_state WHERE page_id = ?1",
            [id.as_str()],
            |r| r.get(0),
        )?;
        tx.emit(Event::PageChanged {
            page: id.clone(),
            version,
            revision: revision as u64,
            session: input.session.clone(),
        });
        if took_over_from.is_some() {
            emit_repointed(&tx, &id, &input.session)?;
        }
        tx.commit()?;

        Ok(Published {
            id,
            version,
            took_over_from,
            changed_type_from,
        })
    }

    /// Deletes the page with its versions, state, every reply and every
    /// answer, and the images only it used, and records its id and last
    /// version, in one transaction. Replies go first, since they point
    /// at the answers, and image uses before the versions. The checks run
    /// in a fixed order and a refusal writes nothing and sends nothing:
    /// `NotFound`; for a session, `NotOwner`, then `Protected` for a work
    /// page without force; then `AnswersPending` while any answer is
    /// Claimed, or Held for a session, or when a person's `held_shown`
    /// isn't the Held count. Sends one `PageDeleted` after commit.
    pub fn delete_page(&self, id: &PageId, by: DeleteBy) -> Result<Deleted, Error> {
        let tx = self.write_tx()?;
        let (page_type, owner, version): (String, String, u32) = tx
            .query_row(
                "SELECT type, session_id, current_version FROM pages WHERE id = ?1",
                [id.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        if let DeleteBy::Session { session, force } = &by {
            if owner != session.0 {
                return Err(Error::NotOwner);
            }
            if page_type == PageType::Work.as_str() && !force {
                return Err(Error::Protected);
            }
        }
        // Counted in the same transaction as the deletes below, so no answer
        // can arrive in between.
        let (held, claimed): (u32, u32) = tx.query_row(
            "SELECT count(*) FILTER (WHERE status = 'held'),
                    count(*) FILTER (WHERE status = 'claimed')
               FROM answers WHERE page_id = ?1",
            [id.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let pending = match by {
            _ if claimed > 0 => true,
            DeleteBy::Session { .. } => held > 0,
            DeleteBy::Person { held_shown } => held != held_shown,
        };
        if pending {
            return Err(Error::AnswersPending { held, claimed });
        }

        let images = assets::remove_uses(&tx, id, version.into())?;
        for sql in [
            "DELETE FROM replies WHERE page_id = ?1",
            "DELETE FROM answers WHERE page_id = ?1",
            "DELETE FROM page_versions WHERE page_id = ?1",
            "DELETE FROM page_state WHERE page_id = ?1",
            "DELETE FROM pages WHERE id = ?1",
        ] {
            tx.execute(sql, [id.as_str()])?;
        }
        assets::drop_unused(&tx, &images)?;
        tx.execute(
            "INSERT OR REPLACE INTO deleted_pages (id, last_version, deleted_ms)
             VALUES (?1, ?2, ?3)",
            params![id.as_str(), version, now_ms()],
        )?;
        tx.emit(Event::PageDeleted {
            page: id.clone(),
            version,
            session: SessionId(owner),
        });
        tx.commit()?;
        Ok(Deleted {
            id: id.clone(),
            last_version: version,
            discarded: match by {
                DeleteBy::Person { .. } => held,
                DeleteBy::Session { .. } => 0,
            },
        })
    }

    /// The page's current version data and live state, with the event
    /// position at the moment it was read.
    pub fn page(&self, id: &PageId) -> Result<PageView, Error> {
        let row = self
            .conn
            .query_row(
                "SELECT p.type, p.title, p.session_id, p.current_version, v.data_json,
                        s.state_json, s.revision, p.created_ms,
                        p.unattended_requested_version, p.updated_ms
                   FROM pages p
                   JOIN page_versions v ON v.page_id = p.id AND v.version = p.current_version
                   JOIN page_state s ON s.page_id = p.id
                  WHERE p.id = ?1",
                [id.as_str()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, u32>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, i64>(6)?,
                        r.get::<_, i64>(7)?,
                        r.get::<_, Option<u32>>(8)?,
                        r.get::<_, i64>(9)?,
                    ))
                },
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        let (boot, seq) = self.position();
        let (
            page_type,
            title,
            session,
            version,
            data,
            state,
            revision,
            created_ms,
            unattended,
            updated_ms,
        ) = row;
        Ok(PageView {
            id: id.clone(),
            page_type: page_type.parse()?,
            title,
            session: SessionId(session),
            version,
            data: stored_json(&data)?,
            state: stored_json(&state)?,
            revision: revision as u64,
            created_ms,
            updated_ms,
            unattended_requested_version: unattended,
            unattended_requested: unattended == Some(version),
            boot,
            seq,
        })
    }

    /// The data of one version of a page with the type it was published as,
    /// which may not be the page's type now. Read-only. A page that doesn't
    /// exist is `NotFound`; a version the store no longer keeps, or never
    /// had, is `VersionGone`.
    pub fn version_data(&self, id: &PageId, version: u32) -> Result<(PageType, Value), Error> {
        self.conn
            .query_row("SELECT 1 FROM pages WHERE id = ?1", [id.as_str()], |_| {
                Ok(())
            })
            .optional()?
            .ok_or(Error::NotFound)?;
        let (page_type, data): (String, String) = self
            .conn
            .query_row(
                "SELECT type, data_json FROM page_versions WHERE page_id = ?1 AND version = ?2",
                params![id.as_str(), version],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(Error::VersionGone)?;
        Ok((stored(&page_type)?, stored_json(&data)?))
    }

    /// Every page, oldest first.
    pub fn pages(&self) -> Result<Vec<PageSummary>, Error> {
        self.page_summaries("1", [])
    }

    /// The pages `ids` name, in the order asked with each id once at its
    /// first position, plus the ids with no page, read in one transaction
    /// that writes nothing and sends no event. Each preview is the page
    /// view plus its summary's closed, rewriting, pin and answer counts and
    /// its owner's status.
    pub fn previews(&self, ids: &[PageId]) -> Result<Previews, Error> {
        let mut seen = BTreeSet::new();
        let wanted: Vec<&PageId> = ids.iter().filter(|id| seen.insert(*id)).collect();
        let list: Vec<&str> = wanted.iter().map(|id| id.as_str()).collect();
        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Deferred)?;
        let mut summaries: BTreeMap<PageId, PageSummary> = self
            .page_summaries(
                "p.id IN (SELECT value FROM json_each(?1))",
                [Value::from(list).to_string()],
            )?
            .into_iter()
            .map(|s| (s.id.clone(), s))
            .collect();
        let mut found = Vec::new();
        let mut missing = Vec::new();
        for id in wanted {
            match summaries.remove(id) {
                Some(summary) => found.push((self.page(id)?, summary)),
                None => missing.push(id.clone()),
            }
        }
        let sessions: Vec<SessionId> = found.iter().map(|(v, _)| v.session.clone()).collect();
        let owners = self.owner_statuses(&sessions, now_ms())?;
        let (boot, seq) = self.position();
        // A read: there is nothing to keep.
        tx.rollback()?;
        let pages = found
            .into_iter()
            .map(|(view, summary)| {
                // `owner_statuses` has an entry for every id it is given.
                let owner = owners.get(&view.session).cloned().ok_or(Error::NotFound)?;
                Ok(PagePreview {
                    id: view.id,
                    page_type: view.page_type,
                    title: view.title,
                    session: view.session,
                    version: view.version,
                    data: view.data,
                    state: view.state,
                    revision: view.revision,
                    created_ms: view.created_ms,
                    updated_ms: view.updated_ms,
                    closed: summary.closed,
                    rewriting: summary.rewriting,
                    pinned_ms: summary.pinned_ms,
                    held: summary.held,
                    claimed: summary.claimed,
                    owner,
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(Previews {
            boot,
            seq,
            pages,
            missing,
        })
    }

    /// Page summaries, oldest first, for the pages matching `filter`: a
    /// fixed SQL condition over `pages p` and `page_state s`, never built
    /// from input; any input goes in `params`.
    pub(crate) fn page_summaries(
        &self,
        filter: &str,
        params: impl rusqlite::Params,
    ) -> Result<Vec<PageSummary>, Error> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT p.id, p.type, p.title, p.session_id, p.current_version, s.revision,
                    json_type(s.state_json, '$.closed') = 'true',
                    json_type(s.state_json, '$.rewriting') = 'true', p.created_ms,
                    p.updated_ms, p.pinned_ms,
                    (SELECT count(*) FROM answers a
                      WHERE a.page_id = p.id AND a.status = 'held'),
                    (SELECT count(*) FROM answers a
                      WHERE a.page_id = p.id AND a.status = 'claimed')
               FROM pages p JOIN page_state s ON s.page_id = p.id
              WHERE {filter}
              ORDER BY p.created_ms, p.id"
        ))?;
        let rows = stmt.query_map(params, |r| {
            Ok(SummaryRow {
                id: r.get(0)?,
                page_type: r.get(1)?,
                title: r.get(2)?,
                session: r.get(3)?,
                version: r.get(4)?,
                revision: r.get(5)?,
                closed: r.get(6)?,
                rewriting: r.get(7)?,
                created_ms: r.get(8)?,
                updated_ms: r.get(9)?,
                pinned_ms: r.get(10)?,
                held: r.get(11)?,
                claimed: r.get(12)?,
            })
        })?;
        rows.map(|row| {
            let row = row?;
            Ok(PageSummary {
                id: PageId(row.id),
                page_type: row.page_type.parse()?,
                title: row.title,
                session: SessionId(row.session),
                version: row.version,
                revision: row.revision as u64,
                closed: row.closed.unwrap_or(false),
                rewriting: row.rewriting.unwrap_or(false),
                created_ms: row.created_ms,
                updated_ms: row.updated_ms,
                pinned_ms: row.pinned_ms,
                held: row.held,
                claimed: row.claimed,
            })
        })
        .collect()
    }

    /// Pins or unpins the page, in one transaction, and returns its
    /// `pinned_ms` afterwards. Pinning sets it to now; unpinning clears it.
    /// When the page is already as asked, nothing is written and no event
    /// is sent, so a repeated pin keeps the first pin's time. `NotFound`
    /// for an id with no page. Sends `PagePinned` after commit.
    pub fn set_pinned(&self, id: &PageId, pinned: bool) -> Result<Option<i64>, Error> {
        let tx = self.write_tx()?;
        let current: Option<i64> = tx
            .query_row(
                "SELECT pinned_ms FROM pages WHERE id = ?1",
                [id.as_str()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        if current.is_some() == pinned {
            return Ok(current);
        }
        let next = pinned.then(now_ms);
        tx.execute(
            "UPDATE pages SET pinned_ms = ?2 WHERE id = ?1",
            params![id.as_str(), next],
        )?;
        tx.emit(Event::PagePinned {
            page: id.clone(),
            pinned,
        });
        tx.commit()?;
        Ok(next)
    }

    /// Applies a JSON merge patch to the page's state and returns the new
    /// revision. With `if_revision`, the patch applies only at that revision.
    /// A patch whose result breaks the type's state shape writes nothing.
    pub fn patch_state(
        &self,
        id: &PageId,
        patch: Value,
        if_revision: Option<u64>,
    ) -> Result<u64, Error> {
        shapes::encode(&patch)?;
        let tx = self.write_tx()?;
        let (page_type, state_json, revision, version, session): (
            String,
            String,
            i64,
            u32,
            String,
        ) = tx
            .query_row(
                "SELECT p.type, s.state_json, s.revision, p.current_version, p.session_id
                   FROM pages p JOIN page_state s ON s.page_id = p.id
                  WHERE p.id = ?1",
                [id.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        // The schema keeps revisions at 1 or more.
        let revision = revision as u64;
        if let Some(expected) = if_revision
            && expected != revision
        {
            return Err(Error::RevisionMismatch { current: revision });
        }
        let page_type: PageType = page_type.parse()?;
        let mut state = stored_json(&state_json)?;
        shapes::merge_patch(&mut state, &patch);
        let text = shapes::encode(&state)?;
        shapes::parse_state(page_type, &state)?;
        let next = revision + 1;
        tx.execute(
            "UPDATE page_state SET state_json = ?2, revision = ?3 WHERE page_id = ?1",
            params![id.as_str(), text, next as i64],
        )?;
        tx.execute(
            "UPDATE pages SET updated_ms = ?2 WHERE id = ?1",
            params![id.as_str(), now_ms()],
        )?;
        tx.emit(Event::PageChanged {
            page: id.clone(),
            version,
            revision: next,
            session: SessionId(session),
        });
        tx.commit()?;
        Ok(next)
    }
}

/// One row of [`Store::page_summaries`], before its text is parsed.
struct SummaryRow {
    id: String,
    page_type: String,
    title: String,
    session: String,
    version: u32,
    revision: i64,
    closed: Option<bool>,
    rewriting: Option<bool>,
    created_ms: i64,
    updated_ms: i64,
    pinned_ms: Option<i64>,
    held: u32,
    claimed: u32,
}

/// Refuses the first image in `refs` (paths and ids, in reading order) that
/// the store doesn't hold, with `InvalidData` at its path.
fn check_images_stored(tx: &Transaction<'_>, refs: &[(String, &str)]) -> Result<(), Error> {
    let mut stmt = tx.prepare("SELECT 1 FROM assets WHERE sha256 = ?1")?;
    for (path, asset) in refs {
        if !stmt.exists([asset])? {
            return Err(Error::InvalidData { path: path.clone() });
        }
    }
    Ok(())
}

/// Refuses with `TooLarge{what:"page_assets"}` when the distinct images the
/// page's kept versions use come to more than [`MAX_PAGE_ASSET_BYTES`].
fn check_image_budget(tx: &Transaction<'_>, page: &PageId) -> Result<(), Error> {
    let bytes: i64 = tx.query_row(
        "SELECT coalesce(sum(size), 0) FROM assets
          WHERE sha256 IN (SELECT sha256 FROM page_version_assets WHERE page_id = ?1)",
        [page.as_str()],
        |r| r.get(0),
    )?;
    if bytes as u64 > MAX_PAGE_ASSET_BYTES {
        return Err(Error::TooLarge {
            what: "page_assets",
        });
    }
    Ok(())
}

/// Queues `AnswerChanged` for each answer that was Held when the page was
/// taken over, in delivery order, carrying the new owner. Claimed answers
/// send theirs later, when they are acked or their lease expires.
fn emit_repointed(tx: &WriteTx<'_>, page: &PageId, owner: &SessionId) -> Result<(), Error> {
    let mut stmt =
        tx.prepare("SELECT id FROM answers WHERE page_id = ?1 AND status = 'held' ORDER BY seq")?;
    let ids = stmt.query_map([page.as_str()], |r| r.get::<_, String>(0))?;
    for id in ids {
        tx.emit(Event::AnswerChanged {
            answer: crate::answers::answer_id(&id?)?,
            page: page.clone(),
            session: owner.clone(),
            status: AnswerStatus::Held,
        });
    }
    Ok(())
}

/// Whether a new version starts a new round: true for the types that ask
/// something (options, decisions, plan, draft, blocks) and for reports. A
/// page may change between these and no others.
fn opens_rounds(page_type: PageType) -> bool {
    !matches!(page_type, PageType::Checks | PageType::Work)
}

/// Refuses to change a page's type to or from checks or work, whose rows are
/// live state that the change would erase, and then for anyone but its owner:
/// a session that means to take the page over publishes in the page's own
/// type first (change-page-type D1, D2, D5).
fn check_type_change(current: PageType, next: PageType, is_owner: bool) -> Result<(), Error> {
    let why = if !(opens_rounds(current) && opens_rounds(next)) {
        TypeChangeRefusal::LiveRows
    } else if !is_owner {
        TypeChangeRefusal::NotOwner
    } else {
        return Ok(());
    };
    Err(Error::TypeChangeRefused { current, why })
}

/// Empties the state of a page that changes type, bumping the revision only
/// if there was any. What is left after [`ROUND_KEYS`] (`updated`, `charts`)
/// belongs to the old type, and the new one would refuse every later patch
/// over it (change-page-type D4).
fn empty_state(tx: &Transaction<'_>, id: &PageId) -> Result<(), Error> {
    // State is always stored as compact JSON, so an empty one is `{}`.
    tx.execute(
        "UPDATE page_state SET state_json = '{}', revision = revision + 1
          WHERE page_id = ?1 AND state_json <> '{}'",
        [id.as_str()],
    )?;
    Ok(())
}

/// Clears the last round's [`ROUND_KEYS`], bumping the revision only if one
/// of them was set.
fn reopen(tx: &rusqlite::Transaction<'_>, id: &PageId) -> Result<(), Error> {
    let (state_json, revision): (String, i64) = tx.query_row(
        "SELECT state_json, revision FROM page_state WHERE page_id = ?1",
        [id.as_str()],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut state = stored_json(&state_json)?;
    let Some(fields) = state.as_object_mut() else {
        return Ok(());
    };
    let cleared = ROUND_KEYS
        .iter()
        .filter(|key| fields.remove(**key).is_some())
        .count();
    if cleared > 0 {
        tx.execute(
            "UPDATE page_state SET state_json = ?2, revision = ?3 WHERE page_id = ?1",
            params![id.as_str(), state.to_string(), revision + 1],
        )?;
    }
    Ok(())
}

/// The path as text: absolute and UTF-8, else `InvalidData{path: field}`.
/// M4 resumes sessions in the recorded folder, so a relative or empty path
/// is refused.
pub(crate) fn path_text<'a>(path: &'a Path, field: &str) -> Result<&'a str, Error> {
    path.to_str()
        .filter(|_| path.is_absolute())
        .ok_or_else(|| Error::InvalidData {
            path: field.to_owned(),
        })
}
