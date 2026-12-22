mod common;

use ao_core::assets::{
    Added, AssetId, MAX_ASSET_BYTES, MAX_ASSET_SIDE, MediaType, UNUSED_ASSET_TTL_MS,
};
use ao_core::model::PageId;
use ao_core::{Error, Store};
use rusqlite::Connection;
use tempfile::TempDir;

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

    let page = |id: &str| PageId::parse(id).unwrap();
    assert_eq!(
        home.store.page_asset(&page("page-a"), &x).unwrap(),
        (MediaType::Webp, used)
    );
    for (id, asset) in [
        ("page-a", &y),
        ("page-b", &x),
        ("page-c", &x),
        ("page-a", &AssetId::of(b"never added")),
    ] {
        let got = home.store.page_asset(&page(id), asset);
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
