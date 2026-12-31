mod common;

use std::path::PathBuf;

use ao_core::assets::{
    Added, AssetId, MAX_ASSET_BYTES, MAX_ASSET_SIDE, MAX_PAGE_ASSET_BYTES, MediaType,
    UNUSED_ASSET_TTL_MS,
};
use ao_core::model::{HostId, PageId, PageType, SessionId};
use ao_core::{Error, PublishInput, Published, Store};
use rusqlite::Connection;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::broadcast::error::TryRecvError;

use common::images;

struct Home {
    dir: TempDir,
    store: Store,
}

impl Home {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let store = Store::open(&dir.path().join("agent-office.sqlite")).unwrap();
        Self { dir, store }
    }

    /// A second connection, for rows the store API doesn't show.
    fn raw(&self) -> Connection {
        ao_core::open(&self.dir.path().join("agent-office.sqlite")).unwrap()
    }

    /// The ids of every stored image, sorted.
    fn stored(&self) -> Vec<String> {
        let conn = self.raw();
        let mut stmt = conn
            .prepare("SELECT sha256 FROM assets ORDER BY sha256")
            .unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    /// Records that version 1 of a new page `page` uses `asset`.
    fn use_on_page(&self, page: &str, asset: &AssetId) {
        let conn = self.raw();
        conn.execute(
            "INSERT INTO pages (id, type, title, session_id, current_version, created_ms) \
             VALUES (?1, 'options', 'T', 's1', 1, 1)",
            [page],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO page_versions (page_id, version, data_json, created_ms) \
             VALUES (?1, 1, '{}', 1)",
            [page],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO page_version_assets (page_id, version, sha256) VALUES (?1, 1, ?2)",
            [page, asset.as_str()],
        )
        .unwrap();
    }

    /// Adds a square PNG.
    fn add(&self, side: u32) -> AssetId {
        let png = images::png(side, side, None);
        self.store.add_asset(&png).unwrap().asset
    }

    /// Publishes the next version of an options page, with one option for
    /// each image and one with none.
    fn publish(&self, page: &str, images: &[&AssetId]) -> Result<Published, Error> {
        let mut options = vec![json!({"id": "none", "name": "None"})];
        options.extend(images.iter().enumerate().map(|(n, x)| -> Value {
            json!({"id": format!("o{n}"), "name": "O",
                   "images": [{"asset": x.as_str(), "alt": "A mock-up"}]})
        }));
        self.store.publish(PublishInput {
            id: page_id(page),
            page_type: PageType::Options,
            title: "Pick".into(),
            data: json!({"questions": [{"id": "q", "title": "Q", "options": options}]}),
            state: None,
            create_only: false,
            unattended_requested: false,
            session: SessionId("s1".into()),
            folder: PathBuf::from("/work/project"),
            records_dir: PathBuf::from("/work/config"),
            host: HostId::parse("host-a").unwrap(),
        })
    }

    fn holds(&self, asset: &AssetId) -> bool {
        self.stored().iter().any(|s| s == asset.as_str())
    }

    /// Whether the page serves the image.
    fn serves(&self, page: &str, asset: &AssetId) -> bool {
        match self.store.page_asset(&page_id(page), asset) {
            Ok(_) => true,
            Err(Error::NotFound) => false,
            Err(e) => panic!("{e:?}"),
        }
    }

    /// The images each kept version of each page uses.
    fn uses(&self) -> Vec<(String, u32, String)> {
        self.raw()
            .prepare("SELECT page_id, version, sha256 FROM page_version_assets ORDER BY 1, 2, 3")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn assert_foreign_keys_hold(&self) {
        let broken: i64 = self
            .raw()
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(broken, 0);
    }
}

fn page_id(id: &str) -> PageId {
    PageId::parse(id).unwrap()
}

fn assert_bad_body(name: &str, got: Result<Added, Error>) {
    assert!(
        matches!(&got, Err(Error::InvalidData { path }) if path == "body"),
        "{name}: {got:?}"
    );
}

fn assert_too_large(want: &str, got: Result<Added, Error>) {
    assert!(
        matches!(&got, Err(Error::TooLarge { what }) if *what == want),
        "{want}: {got:?}"
    );
}

#[test]
fn asset_type_comes_from_magic_bytes() {
    let home = Home::new();
    let accepted = [
        (images::png(30, 20, None), "image/png", 30, 20),
        (images::jpeg_header(640, 480, false), "image/jpeg", 640, 480),
        (images::jpeg_header(300, 700, true), "image/jpeg", 300, 700),
        (images::webp_lossy(550, 368), "image/webp", 550, 368),
        (images::webp_lossless(386, 395), "image/webp", 386, 395),
        (images::webp_extended(4_000, 257), "image/webp", 4_000, 257),
    ];
    let mut ids = Vec::new();
    for (bytes, media_type, width, height) in &accepted {
        let added = home.store.add_asset(bytes).unwrap();
        assert_eq!(
            added,
            Added {
                asset: AssetId::of(bytes),
                media_type,
                width: *width,
                height: *height,
                bytes: bytes.len() as u64,
                existing: false,
            }
        );
        let row: (String, i64, u32, u32, Vec<u8>) = home
            .raw()
            .query_row(
                "SELECT media_type, size, width, height, bytes FROM assets WHERE sha256 = ?1",
                [added.asset.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        assert_eq!(
            row,
            (
                media_type.to_string(),
                bytes.len() as i64,
                *width,
                *height,
                bytes.clone()
            )
        );
        ids.push(added.asset.as_str().to_owned());
    }
    ids.sort();
    assert_eq!(home.stored(), ids);

    let cut = &images::png(30, 20, None)[..20];
    for (name, bytes) in [
        ("gif", images::GIF),
        ("svg", images::SVG),
        ("pdf", images::PDF),
        ("text", images::TEXT),
        ("cut png", cut),
        ("empty", b""),
    ] {
        assert_bad_body(name, home.store.add_asset(bytes));
    }
    assert_eq!(home.stored(), ids);
    home.assert_foreign_keys_hold();
}

#[test]
fn asset_limits_are_2_mib_and_4096_px() {
    assert_eq!((MAX_ASSET_BYTES, MAX_ASSET_SIDE), (2_097_152, 4_096));
    let home = Home::new();

    let full = home
        .store
        .add_asset(&images::png(8, 8, Some(2_097_152)))
        .unwrap();
    assert_eq!((full.bytes, full.width, full.height), (2_097_152, 8, 8));
    let wide = home
        .store
        .add_asset(&images::png(4_096, 4_096, None))
        .unwrap();
    assert_eq!((wide.width, wide.height), (4_096, 4_096));
    let mut ids = [full, wide].map(|a| a.asset.as_str().to_owned());
    ids.sort();
    assert_eq!(home.stored(), ids);

    let over = images::png(8, 8, Some(2_097_153));
    assert_too_large("asset", home.store.add_asset(&over));
    for (width, height) in [(4_097, 1), (1, 4_097)] {
        let over = images::png(width, height, None);
        assert_too_large("asset_pixels", home.store.add_asset(&over));
    }
    assert_eq!(home.stored(), ids);
    home.assert_foreign_keys_hold();
}

#[test]
fn same_bytes_are_stored_once() {
    let home = Home::new();
    let png = images::png(12, 9, None);
    let first = home.store.add_asset(&png).unwrap();
    assert!(!first.existing);
    let conn = home.raw();
    conn.execute("UPDATE assets SET uploaded_ms = 1", [])
        .unwrap();

    let second = home.store.add_asset(&png).unwrap();
    assert_eq!(
        second,
        Added {
            existing: true,
            ..first.clone()
        }
    );
    assert_eq!(home.stored(), [first.asset.as_str()]);
    // Adding it again restarted its 24 hours.
    let uploaded: i64 = conn
        .query_row("SELECT uploaded_ms FROM assets", [], |r| r.get(0))
        .unwrap();
    assert!(uploaded > 1_700_000_000_000, "{uploaded}");

    for page in ["page-a", "page-b"] {
        home.publish(page, &[&first.asset]).unwrap();
    }
    assert_eq!(home.stored(), [first.asset.as_str()]);
    for page in ["page-a", "page-b"] {
        let (_, bytes) = home.store.page_asset(&page_id(page), &first.asset).unwrap();
        assert_eq!(bytes, png);
    }
    home.assert_foreign_keys_hold();
}

#[test]
fn page_asset_serves_only_what_the_page_uses() {
    let home = Home::new();
    let used = images::webp_lossy(20, 10);
    let x = home.store.add_asset(&used).unwrap().asset;
    let y = home
        .store
        .add_asset(&images::png(5, 5, None))
        .unwrap()
        .asset;
    home.use_on_page("page-a", &x);
    home.use_on_page("page-b", &y);

    assert_eq!(
        home.store.page_asset(&page_id("page-a"), &x).unwrap(),
        (MediaType::Webp, used)
    );
    for (id, asset) in [
        ("page-a", &y),
        ("page-b", &x),
        ("page-c", &x),
        ("page-a", &AssetId::of(b"never added")),
    ] {
        let got = home.store.page_asset(&page_id(id), asset);
        assert!(matches!(got, Err(Error::NotFound)), "{id}: {got:?}");
    }
    home.assert_foreign_keys_hold();
}

#[test]
fn prune_assets_keeps_used_images_and_the_last_24_hours() {
    assert_eq!(UNUSED_ASSET_TTL_MS, 86_400_000);
    let home = Home::new();
    let add = |side: u32, at: i64| {
        home.store
            .add_asset_at(&images::png(side, side, None), at)
            .unwrap()
            .asset
    };
    let unused = add(1, 1_000);
    let used = add(2, 1_000);
    home.use_on_page("page-a", &used);
    let mut both = [unused.as_str(), used.as_str()];
    both.sort();

    // Exactly 24 hours old is not yet more than 24 hours old.
    assert_eq!(home.store.prune_assets(86_401_000).unwrap(), 0);
    assert_eq!(home.stored(), both);
    assert_eq!(home.store.prune_assets(86_401_001).unwrap(), 1);
    assert_eq!(home.stored(), [used.as_str()]);
    home.assert_foreign_keys_hold();
}

#[test]
fn image_is_kept_while_a_kept_version_uses_it() {
    let home = Home::new();
    let [x, y] = [1, 2].map(|side| home.add(side));
    home.publish("page-a", &[&x, &y]).unwrap();
    home.publish("page-a", &[&y]).unwrap();
    for version in 3..=10 {
        assert_eq!(home.publish("page-a", &[]).unwrap().version, version);
        assert!(home.holds(&x) && home.holds(&y), "version {version}");
    }
    assert!(home.serves("page-a", &x));

    // Version 11 prunes version 1, the last to use X. Adding X again just
    // before doesn't save it.
    home.add(1);
    home.publish("page-a", &[]).unwrap();
    assert!(!home.holds(&x));
    assert!(!home.serves("page-a", &x));
    // Version 2 still uses Y, until version 12 prunes it.
    assert!(home.serves("page-a", &y));
    home.publish("page-a", &[]).unwrap();
    assert_eq!(home.stored(), [""; 0]);
    assert_eq!(home.uses(), []);

    // A version that takes up again what only the version it prunes used
    // keeps it.
    let x = home.add(1);
    home.publish("page-b", &[&x]).unwrap();
    for _ in 2..=10 {
        home.publish("page-b", &[]).unwrap();
    }
    assert_eq!(home.publish("page-b", &[&x]).unwrap().version, 11);
    assert_eq!(home.uses(), [("page-b".into(), 11, x.as_str().into())]);
    assert!(home.serves("page-b", &x));
    home.assert_foreign_keys_hold();
}

#[test]
fn image_used_by_another_page_survives_a_prune() {
    let home = Home::new();
    let x = home.add(1);
    home.publish("page-a", &[&x]).unwrap();
    home.publish("page-b", &[&x]).unwrap();
    for _ in 2..=11 {
        home.publish("page-a", &[]).unwrap();
    }
    assert_eq!(home.uses(), [("page-b".into(), 1, x.as_str().into())]);
    assert!(home.holds(&x));
    assert!(home.serves("page-b", &x));
    assert!(!home.serves("page-a", &x));
    home.assert_foreign_keys_hold();
}

#[test]
fn prune_removes_unused_uploads_after_24_hours() {
    const MINUTE: i64 = 60_000;
    const HOUR: i64 = 60 * MINUTE;
    let home = Home::new();
    let add = |side: u32, at: i64| {
        let png = images::png(side, side, None);
        home.store.add_asset_at(&png, at).unwrap().asset
    };
    let added = 1_000 * HOUR;
    let prune = added + 24 * HOUR + MINUTE;
    let x = add(1, added);
    let y = add(2, added);
    let z = add(3, prune - 25 * HOUR);
    assert_eq!(add(3, prune - HOUR), z);
    home.publish("page-a", &[&y]).unwrap();

    assert_eq!(home.store.prune_assets(prune - 2 * MINUTE).unwrap(), 0);
    assert!(home.holds(&x) && home.holds(&y) && home.holds(&z));
    assert_eq!(home.store.prune_assets(prune).unwrap(), 1);
    assert!(!home.holds(&x));
    assert!(home.holds(&y) && home.holds(&z));

    // With nothing to remove, nothing is written: another connection sees
    // no change.
    let conn = home.raw();
    let data_version = || -> i64 {
        conn.query_row("PRAGMA data_version", [], |r| r.get(0))
            .unwrap()
    };
    let before = data_version();
    assert_eq!(home.store.prune_assets(prune).unwrap(), 0);
    assert_eq!(data_version(), before);
    home.assert_foreign_keys_hold();
}

#[test]
fn page_image_budget_counts_distinct_images_in_kept_versions() {
    assert_eq!(MAX_PAGE_ASSET_BYTES, 16_777_216);
    let home = Home::new();
    // 2 MiB each, told apart by their height.
    let full = |height: u32| {
        let png = images::png(8, height, Some(MAX_ASSET_BYTES));
        home.store.add_asset(&png).unwrap().asset
    };
    let nine: Vec<AssetId> = (1..=9).map(full).collect();
    let nine: Vec<&AssetId> = nine.iter().collect();
    let refused = |page: &str, images: &[&AssetId]| {
        let mut rx = home.store.subscribe();
        let position = home.store.position();
        let rows = || {
            let count = |table: &str| -> i64 {
                home.raw()
                    .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                    .unwrap()
            };
            let versions = ["pages", "page_versions", "page_state", "sessions"].map(count);
            (versions, home.uses(), home.stored())
        };
        let before = rows();
        let got = home.publish(page, images);
        assert!(
            matches!(
                got,
                Err(Error::TooLarge {
                    what: "page_assets"
                })
            ),
            "{page}: {got:?}"
        );
        assert_eq!(rows(), before, "{page}");
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)), "{page}");
        assert_eq!(home.store.position(), position, "{page}");
        home.assert_foreign_keys_hold();
    };

    // A first publish over the budget leaves no page behind.
    refused("page-a", &nine);
    // Eight across four versions come to exactly 16 MiB, and using them
    // again adds nothing.
    for images in [
        &nine[..3],
        &nine[3..6],
        &nine[6..7],
        &nine[7..8],
        &nine[..8],
    ] {
        home.publish("page-a", images).unwrap();
    }
    refused("page-a", &nine[8..]);
    let small = home.add(1);
    refused("page-a", &[&small]);
    refused("page-b", &nine);
    assert_eq!(home.store.page(&page_id("page-a")).unwrap().version, 5);
    // Each page has a budget of its own.
    home.publish("page-b", &nine[1..]).unwrap();

    // Images only a version this publish prunes used don't count.
    let old = full(10);
    home.publish("page-c", &[&old]).unwrap();
    home.publish("page-c", &nine[..7]).unwrap();
    for _ in 3..=10 {
        home.publish("page-c", &[]).unwrap();
    }
    refused("page-c", &[nine[7], &small]);
    assert!(home.serves("page-c", &old));
    home.publish("page-c", &[nine[7]]).unwrap();
    assert!(!home.holds(&old));
    home.assert_foreign_keys_hold();
}
