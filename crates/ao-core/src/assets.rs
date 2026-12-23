//! Images, stored once each by the SHA-256 of their bytes.
//!
//! The bytes come from outside, so [`sniff`] trusts none of them: the type is
//! the signature's, whatever name or type the sender gave, and every read of
//! a header is bounds-checked.

use rusqlite::types::Type;
use rusqlite::{OptionalExtension, Transaction, params};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::error::Error;
use crate::model::PageId;
use crate::store::{Store, now_ms};

/// The most bytes one image may have.
pub const MAX_ASSET_BYTES: usize = 2 * 1024 * 1024;
/// The most pixels an image may have on a side.
pub const MAX_ASSET_SIDE: u32 = 4_096;
/// The most bytes the distinct images of a page's kept versions may add up to.
pub const MAX_PAGE_ASSET_BYTES: u64 = 16 * 1024 * 1024;
/// How long an image no kept version uses is kept after it was last added.
pub const UNUSED_ASSET_TTL_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum MediaType {
    Png,
    Jpeg,
    Webp,
}

impl MediaType {
    pub fn as_str(self) -> &'static str {
        match self {
            MediaType::Png => "image/png",
            MediaType::Jpeg => "image/jpeg",
            MediaType::Webp => "image/webp",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [MediaType::Png, MediaType::Jpeg, MediaType::Webp]
            .into_iter()
            .find(|m| m.as_str() == s)
    }
}

/// What an image's header says it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageInfo {
    pub media_type: MediaType,
    pub width: u32,
    pub height: u32,
}

/// Reads an image's type from its signature and its sides from its header,
/// and nothing after them. Refuses, in this order: more than
/// [`MAX_ASSET_BYTES`] with `TooLarge{what:"asset"}`; another type, a header
/// that can't be read or a side of 0 with `InvalidData{path:"body"}`; a side
/// over [`MAX_ASSET_SIDE`] with `TooLarge{what:"asset_pixels"}`.
pub fn sniff(bytes: &[u8]) -> Result<ImageInfo, Error> {
    if bytes.len() > MAX_ASSET_BYTES {
        return Err(Error::TooLarge { what: "asset" });
    }
    let (media_type, sides) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        (MediaType::Png, png_sides(bytes))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        (MediaType::Jpeg, jpeg_sides(bytes))
    } else if bytes.starts_with(b"RIFF") && array(bytes, 8) == Some(*b"WEBP") {
        (MediaType::Webp, webp_sides(bytes))
    } else {
        return Err(unreadable());
    };
    let (width, height) = sides
        .filter(|&(w, h)| w > 0 && h > 0)
        .ok_or_else(unreadable)?;
    if width > MAX_ASSET_SIDE || height > MAX_ASSET_SIDE {
        return Err(Error::TooLarge {
            what: "asset_pixels",
        });
    }
    Ok(ImageInfo {
        media_type,
        width,
        height,
    })
}

fn unreadable() -> Error {
    Error::InvalidData {
        path: "body".into(),
    }
}

/// The `N` bytes at `at`, or `None` if they aren't all there.
fn array<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..)?.first_chunk().copied()
}

/// The sides in `IHDR`, which comes first, is 13 bytes long and must be
/// there whole, CRC included.
fn png_sides(bytes: &[u8]) -> Option<(u32, u32)> {
    let chunk: [u8; 25] = array(bytes, 8)?;
    if !chunk.starts_with(b"\0\0\0\x0DIHDR") {
        return None;
    }
    Some((
        u32::from_be_bytes(array(&chunk, 8)?),
        u32::from_be_bytes(array(&chunk, 12)?),
    ))
}

/// The sides in the first frame header, found by walking the segments
/// before it.
fn jpeg_sides(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    loop {
        if *bytes.get(at)? != 0xFF {
            return None;
        }
        // Any number of fill bytes may come before the marker.
        while *bytes.get(at)? == 0xFF {
            at += 1;
        }
        let marker = bytes[at];
        at += 1;
        match marker {
            // TEM and RST0 to RST7 stand alone, with no length.
            0x01 | 0xD0..=0xD7 => continue,
            // A stuffed zero, a second start, the end or a scan: no frame
            // header came first.
            0x00 | 0xD8..=0xDA => return None,
            _ => {}
        }
        // The length counts its own two bytes.
        let len = usize::from(u16::from_be_bytes(array(bytes, at)?));
        if len < 2 {
            return None;
        }
        let segment = bytes.get(at..at + len)?;
        // SOF0 to SOF15, but for DHT, JPG and DAC, which share their range.
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            // Length, sample precision, height, width, component count.
            let [_, _, _, h1, h0, w1, w0, _] = array(segment, 0)?;
            return Some((
                u16::from_be_bytes([w1, w0]).into(),
                u16::from_be_bytes([h1, h0]).into(),
            ));
        }
        at += len;
    }
}

/// The sides in the first chunk, whose kind says how they are held.
fn webp_sides(bytes: &[u8]) -> Option<(u32, u32)> {
    let kind: [u8; 4] = array(bytes, 12)?;
    let size = u32::from_le_bytes(array(bytes, 16)?) as usize;
    let data = bytes.get(20..)?;
    let data = &data[..data.len().min(size)];
    match &kind {
        // A key frame's tag (its low bit 0), start code, then each side in
        // 14 bits under 2 bits of scale.
        b"VP8 " => {
            let [tag, _, _, 0x9D, 0x01, 0x2A, w0, w1, h0, h1] = array(data, 0)? else {
                return None;
            };
            if tag & 1 != 0 {
                return None;
            }
            let side = |bytes| u32::from(u16::from_le_bytes(bytes) & 0x3FFF);
            Some((side([w0, w1]), side([h0, h1])))
        }
        // A signature byte, then each side less one in 14 bits, an alpha
        // bit and a 3-bit version that must be 0.
        b"VP8L" => {
            let [0x2F, b0, b1, b2, b3] = array(data, 0)? else {
                return None;
            };
            let bits = u32::from_le_bytes([b0, b1, b2, b3]);
            if bits >> 29 != 0 {
                return None;
            }
            Some(((bits & 0x3FFF) + 1, (bits >> 14 & 0x3FFF) + 1))
        }
        // Flags and reserved bytes, then each side less one in 24 bits.
        b"VP8X" => {
            let [_, _, _, _, w0, w1, w2, h0, h1, h2] = array(data, 0)?;
            let side = |b0, b1, b2| u32::from_le_bytes([b0, b1, b2, 0]) + 1;
            Some((side(w0, w1, w2), side(h0, h1, h2)))
        }
        _ => None,
    }
}

/// An image's id: the SHA-256 of its bytes, as 64 lowercase hex characters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct AssetId(String);

impl AssetId {
    /// Checks the id format, refusing with `InvalidData{path:"asset"}`.
    pub fn parse(s: &str) -> Result<Self, Error> {
        let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        if s.len() == 64 && s.bytes().all(hex) {
            Ok(Self(s.to_owned()))
        } else {
            Err(Error::InvalidData {
                path: "asset".into(),
            })
        }
    }

    /// The id of these bytes.
    pub fn of(bytes: &[u8]) -> Self {
        let digest = Sha256::digest(bytes);
        Self(digest.iter().map(|b| format!("{b:02x}")).collect())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What adding an image reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Added {
    pub asset: AssetId,
    pub media_type: &'static str,
    pub width: u32,
    pub height: u32,
    /// The image's size in bytes.
    pub bytes: u64,
    /// Whether the store already held it.
    pub existing: bool,
}

impl Store {
    /// Adds an image now: [`add_asset_at`](Self::add_asset_at).
    pub fn add_asset(&self, bytes: &[u8]) -> Result<Added, Error> {
        self.add_asset_at(bytes, now_ms())
    }

    /// Checks an image ([`sniff`]) and stores it, last added at `now_ms`.
    /// If the store already holds these bytes, only that time changes, which
    /// restarts the image's [`UNUSED_ASSET_TTL_MS`]. Public so tests set the
    /// clock.
    pub fn add_asset_at(&self, bytes: &[u8], now_ms: i64) -> Result<Added, Error> {
        let info = sniff(bytes)?;
        let asset = AssetId::of(bytes);
        let media_type = info.media_type.as_str();
        let tx = self.write_tx()?;
        let existing = tx.execute(
            "UPDATE assets SET uploaded_ms = ?2 WHERE sha256 = ?1",
            params![asset.as_str(), now_ms],
        )? > 0;
        if !existing {
            tx.execute(
                "INSERT INTO assets (sha256, media_type, size, width, height, bytes, uploaded_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    asset.as_str(),
                    media_type,
                    bytes.len() as i64,
                    info.width,
                    info.height,
                    bytes,
                    now_ms
                ],
            )?;
        }
        tx.commit()?;
        Ok(Added {
            asset,
            media_type,
            width: info.width,
            height: info.height,
            bytes: bytes.len() as u64,
            existing,
        })
    }

    /// An image's type and bytes, if a kept version of `page` uses it. Fails
    /// with `NotFound` alike when there is no such page, no such image, or
    /// the page doesn't use it.
    pub fn page_asset(
        &self,
        page: &PageId,
        asset: &AssetId,
    ) -> Result<(MediaType, Vec<u8>), Error> {
        self.conn
            .query_row(
                "SELECT media_type, bytes FROM assets
                  WHERE sha256 = ?2
                    AND EXISTS (SELECT 1 FROM page_version_assets
                                 WHERE page_id = ?1 AND sha256 = ?2)",
                [page.as_str(), asset.as_str()],
                |r| {
                    let media_type =
                        MediaType::parse(r.get_ref(0)?.as_str()?).ok_or_else(|| {
                            rusqlite::Error::FromSqlConversionFailure(
                                0,
                                Type::Text,
                                "stored media type is unknown".into(),
                            )
                        })?;
                    Ok((media_type, r.get(1)?))
                },
            )
            .optional()?
            .ok_or(Error::NotFound)
    }

    /// Deletes every image that no kept version of any page uses and that
    /// was last added more than [`UNUSED_ASSET_TTL_MS`] before `now_ms`.
    /// Returns how many went.
    pub fn prune_assets(&self, now_ms: i64) -> Result<usize, Error> {
        let cutoff = now_ms.saturating_sub(UNUSED_ASSET_TTL_MS);
        let tx = self.write_tx()?;
        let n = tx.execute(
            "DELETE FROM assets
              WHERE uploaded_ms < ?1
                AND NOT EXISTS (SELECT 1 FROM page_version_assets u
                                 WHERE u.sha256 = assets.sha256)",
            [cutoff],
        )?;
        tx.commit()?;
        Ok(n)
    }
}

/// Deletes what `page`'s versions up to and including `last` record of the
/// images they use, and returns those images' ids, for [`drop_unused`]. Run
/// it before those versions are deleted: the records point at them.
pub(crate) fn remove_uses(
    tx: &Transaction<'_>,
    page: &PageId,
    last: i64,
) -> Result<Vec<String>, Error> {
    let mut stmt = tx.prepare(
        "DELETE FROM page_version_assets WHERE page_id = ?1 AND version <= ?2 RETURNING sha256",
    )?;
    let ids = stmt.query_map(params![page.as_str(), last], |r| r.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

/// Deletes each image in `candidates` that no kept version of any page
/// uses, however recently it was added (owner decision 12/17/2026).
pub(crate) fn drop_unused(tx: &Transaction<'_>, candidates: &[String]) -> Result<(), Error> {
    let mut stmt = tx.prepare(
        "DELETE FROM assets
          WHERE sha256 = ?1
            AND NOT EXISTS (SELECT 1 FROM page_version_assets WHERE sha256 = ?1)",
    )?;
    for asset in candidates {
        stmt.execute([asset])?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(dead_code)]
#[path = "../tests/common/images.rs"]
mod images;

#[cfg(test)]
mod tests {
    use super::*;

    fn info(media_type: MediaType, width: u32, height: u32) -> ImageInfo {
        ImageInfo {
            media_type,
            width,
            height,
        }
    }

    fn assert_unreadable(what: &str, bytes: &[u8]) {
        let got = sniff(bytes);
        assert!(
            matches!(&got, Err(Error::InvalidData { path }) if path == "body"),
            "{what}: {got:?}"
        );
    }

    #[test]
    fn sniff_never_reads_past_the_end() {
        use MediaType::{Jpeg, Png, Webp};
        let mut png = images::png(30, 20, None);
        png.truncate(images::PNG_HEADER_LEN);
        let mut lossless = images::webp_lossless(30, 20);
        // Its last byte is padding.
        lossless.truncate(25);
        let headers = [
            ("png", png, Png),
            ("jpeg", images::jpeg_header(30, 20, false), Jpeg),
            ("progressive", images::jpeg_header(30, 20, true), Jpeg),
            ("lossy", images::webp_lossy(30, 20), Webp),
            ("lossless", lossless, Webp),
            ("extended", images::webp_extended(30, 20), Webp),
        ];
        for (name, header, media_type) in &headers {
            assert_eq!(sniff(header).unwrap(), info(*media_type, 30, 20), "{name}");
            for end in 0..header.len() {
                assert_unreadable(&format!("{name} cut to {end}"), &header[..end]);
            }
            // Any byte changed may read as other sides, but never panics.
            for at in 0..header.len() {
                for value in [0x00, 0x01, 0x7F, 0xFF] {
                    let mut odd = header.clone();
                    odd[at] = value;
                    let _ = sniff(&odd);
                }
            }
        }

        // Headers that lie about their lengths.
        let frame = images::jpeg_frame(0xC0, 30, 20);
        for len in [[0, 0], [0, 1], [0xFF, 0xFF]] {
            let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
            jpeg.extend(len);
            jpeg.extend(&frame);
            assert_unreadable(&format!("APP0 of length {len:?}"), &jpeg);
        }
        let mut short_frame = vec![0xFF, 0xD8];
        short_frame.extend(images::jpeg_segment(0xC0, &[8, 0, 20, 0]));
        short_frame.extend(&frame);
        assert_unreadable("SOF0 too short for its sides", &short_frame);
        assert_unreadable(
            "only fill bytes",
            &[&[0xFF, 0xD8][..], &[0xFF; 64]].concat(),
        );

        let mut png = images::png(30, 20, None);
        png[11] = 12;
        assert_unreadable("IHDR of length 12", &png);
        for (name, mut webp, size) in [
            ("lossy", images::webp_lossy(30, 20), 9),
            ("lossless", images::webp_lossless(30, 20), 4),
            ("extended", images::webp_extended(30, 20), 9),
        ] {
            webp[16] = size;
            assert_unreadable(&format!("{name} chunk of {size} bytes"), &webp);
        }
        let mut webp = images::webp_lossy(30, 20);
        webp[20] |= 1;
        assert_unreadable("lossy, not a key frame", &webp);
        let mut webp = images::webp_lossless(30, 20);
        webp[24] |= 0x20;
        assert_unreadable("lossless, version 1", &webp);
    }

    #[test]
    fn jpeg_skips_markers_that_are_not_frames() {
        let mut jpeg = vec![0xFF, 0xD8];
        // A whole frame header inside APP1's data is not the image's.
        jpeg.extend(images::jpeg_segment(
            0xE1,
            &images::jpeg_frame(0xC0, 111, 222),
        ));
        jpeg.extend(images::jpeg_segment(0xC4, &[0; 17]));
        jpeg.extend(images::jpeg_segment(0xCC, &[0; 12]));
        // JPG shares the frames' range but isn't one; TEM and RST0 have no
        // length.
        jpeg.extend(images::jpeg_frame(0xC8, 111, 222));
        jpeg.extend([0xFF, 0x01, 0xFF, 0xD0]);
        // Fill bytes may come before any marker.
        jpeg.extend([0xFF, 0xFF, 0xFF]);
        jpeg.extend(images::jpeg_frame(0xC2, 640, 480));
        assert_eq!(sniff(&jpeg).unwrap(), info(MediaType::Jpeg, 640, 480));

        // The rarer kinds of frame hold their sides the same way.
        for marker in [0xC1, 0xC3, 0xC5, 0xC9, 0xCF] {
            let mut jpeg = vec![0xFF, 0xD8];
            jpeg.extend(images::jpeg_frame(marker, 640, 480));
            assert_eq!(
                sniff(&jpeg).unwrap(),
                info(MediaType::Jpeg, 640, 480),
                "marker {marker:x}"
            );
        }

        // A scan or the end before any frame leaves no sides to read.
        for marker in [0xDA, 0xD9] {
            let mut jpeg = vec![0xFF, 0xD8];
            jpeg.extend(images::jpeg_segment(marker, &[0; 4]));
            jpeg.extend(images::jpeg_frame(0xC0, 640, 480));
            assert_unreadable(&format!("marker {marker:x} first"), &jpeg);
        }
    }

    #[test]
    fn zero_sides_are_refused() {
        for (w, h) in [(0, 0), (0, 5), (5, 0), (0, 5_000), (5_000, 0)] {
            assert_unreadable(
                &format!("png {w}x{h}"),
                &images::png(w.into(), h.into(), None),
            );
            assert_unreadable(&format!("jpeg {w}x{h}"), &images::jpeg_header(w, h, false));
            assert_unreadable(&format!("webp {w}x{h}"), &images::webp_lossy(w, h));
        }
        // The other two WebP kinds hold each side less one: zero reads as 1.
        for webp in [images::webp_lossless(1, 1), images::webp_extended(1, 1)] {
            assert_eq!(sniff(&webp).unwrap(), info(MediaType::Webp, 1, 1));
        }
    }

    #[test]
    fn asset_id_is_lowercase_hex_sha256() {
        // FIPS 180-2's example.
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(AssetId::of(b"abc").as_str(), abc);
        assert_eq!(AssetId::parse(abc).unwrap(), AssetId::of(b"abc"));
        for bad in [
            "",
            &abc[1..],
            &format!("{abc}0"),
            &abc.to_uppercase(),
            &abc.replace('b', "g"),
            &abc.replacen("ba", "é", 1),
        ] {
            let got = AssetId::parse(bad);
            assert!(
                matches!(&got, Err(Error::InvalidData { path }) if path == "asset"),
                "{bad}: {got:?}"
            );
        }
    }
}
