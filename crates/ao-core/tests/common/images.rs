//! Test images, built in code. The PNGs are whole and decode; the JPEG and
//! WebP builders make headers only, which is all the store reads.

/// The bytes of a PNG up to the end of its `IHDR` chunk.
pub const PNG_HEADER_LEN: usize = 33;

/// The most pixel data written as stored blocks. 4,096 by 4,096 pixels are
/// 2,101,248 bytes even at one bit each, which stored blocks can't fit in
/// 2 MiB, so more than this is written as one compressed run.
const MAX_STORED: usize = 1024 * 1024;

pub const GIF: &[u8] = b"GIF89a\x04\x00\x04\x00\x80\x00\x00\x00\x00\x00\xFF\xFF\xFF;";
pub const SVG: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><path d="M0 0h4v4z"/></svg>"#;
pub const PDF: &[u8] = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n%%EOF\n";
pub const TEXT: &[u8] = b"Not an image, only some text.\n";

/// A black one-bit greyscale PNG. With a `size`, a private ancillary chunk
/// pads it to exactly that many bytes.
pub fn png(width: u32, height: u32, size: Option<usize>) -> Vec<u8> {
    let mut ihdr = Vec::new();
    ihdr.extend(width.to_be_bytes());
    ihdr.extend(height.to_be_bytes());
    // Bit depth 1, greyscale, deflate, adaptive filters, no interlace.
    ihdr.extend([1, 0, 0, 0, 0]);

    // Each row is a filter byte and its packed pixels, every one zero.
    let zeros = height as usize * (1 + width.div_ceil(8) as usize);
    let mut idat = vec![0x78, 0x01];
    if zeros <= MAX_STORED {
        idat.extend(stored_zeros(zeros));
    } else {
        idat.extend(packed_zeros(zeros));
    }
    // Adler-32 of that many zeros.
    idat.extend((((zeros % 65_521) as u32) << 16 | 1).to_be_bytes());

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend(chunk(b"IHDR", &ihdr));
    out.extend(chunk(b"IDAT", &idat));
    let end = chunk(b"IEND", &[]);
    if let Some(size) = size {
        // A chunk is 12 bytes plus its data.
        let data = size
            .checked_sub(out.len() + end.len() + 12)
            .expect("the size leaves room for a padding chunk");
        out.extend(chunk(b"paDd", &vec![0; data]));
    }
    out.extend(end);
    if let Some(size) = size {
        assert_eq!(out.len(), size);
    }
    out
}

/// Deflate: `n` zero bytes as stored blocks.
fn stored_zeros(n: usize) -> Vec<u8> {
    const MAX_BLOCK: usize = 65_535;
    let blocks = n.div_ceil(MAX_BLOCK).max(1);
    let mut out = Vec::with_capacity(n + 5 * blocks);
    for i in 0..blocks {
        let len = (n - i * MAX_BLOCK).min(MAX_BLOCK) as u16;
        out.push(u8::from(i + 1 == blocks));
        out.extend(len.to_le_bytes());
        out.extend((!len).to_le_bytes());
        out.resize(out.len() + len as usize, 0);
    }
    out
}

/// Deflate: `n` zero bytes as one fixed-Huffman block, a literal zero and
/// then copies of it.
fn packed_zeros(n: usize) -> Vec<u8> {
    let mut bits: Vec<bool> = Vec::new();
    // Huffman codes go in with their first bit first.
    let mut code = |value: u32, len: u32| {
        bits.extend((0..len).rev().map(|i| value >> i & 1 == 1));
    };
    // The last block (1), of type 01, whose low bit comes first.
    code(0b110, 3);
    let copies = (n - 1) / 258;
    for _ in 0..n - 258 * copies {
        code(0b0011_0000, 8); // The literal 0.
    }
    for _ in 0..copies {
        code(0b1100_0101, 8); // Length 258,
        code(0, 5); // from one byte back.
    }
    code(0, 7); // The end of the block.
    bits.chunks(8)
        .map(|byte| {
            byte.iter()
                .enumerate()
                .fold(0, |b, (i, &bit)| b | u8::from(bit) << i)
        })
        .collect()
}

/// A PNG chunk: length, type, data and CRC-32.
pub fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.extend(kind);
    out.extend(data);
    let crc = crc32(&out[4..]);
    out.extend(crc.to_be_bytes());
    out
}

fn crc32(bytes: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0; 256];
        let mut n = 0;
        while n < 256 {
            let mut c = n as u32;
            let mut bit = 0;
            while bit < 8 {
                c = if c & 1 == 1 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
                bit += 1;
            }
            table[n] = c;
            n += 1;
        }
        table
    };
    !bytes.iter().fold(!0, |c, &b| {
        TABLE[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8)
    })
}

/// A JPEG up to the end of its frame header: `SOI`, a JFIF `APP0`, and
/// `SOF0`, or `SOF2` when progressive.
pub fn jpeg_header(width: u16, height: u16, progressive: bool) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    out.extend(jpeg_segment(
        0xE0,
        b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00",
    ));
    out.extend(jpeg_frame(
        if progressive { 0xC2 } else { 0xC0 },
        width,
        height,
    ));
    out
}

/// A frame header segment: 8-bit samples and three components.
pub fn jpeg_frame(marker: u8, width: u16, height: u16) -> Vec<u8> {
    let mut data = vec![8];
    data.extend(height.to_be_bytes());
    data.extend(width.to_be_bytes());
    data.extend([3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
    jpeg_segment(marker, &data)
}

/// A JPEG marker segment, its length counted for it.
pub fn jpeg_segment(marker: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, marker];
    out.extend((data.len() as u16 + 2).to_be_bytes());
    out.extend(data);
    out
}

/// A lossy WebP up to its frame header's sides (30 bytes). The two scale
/// bits above each 14-bit side are set, since they are not part of it.
pub fn webp_lossy(width: u16, height: u16) -> Vec<u8> {
    let mut data = vec![0x10, 0, 0, 0x9D, 0x01, 0x2A];
    data.extend((width | 1 << 14).to_le_bytes());
    data.extend((height | 2 << 14).to_le_bytes());
    webp(b"VP8 ", &data)
}

/// A lossless WebP up to its sides (25 bytes and one of padding), with its
/// alpha bit set. Sides are 1 or more: the header holds each less one.
pub fn webp_lossless(width: u32, height: u32) -> Vec<u8> {
    let mut data = vec![0x2F];
    data.extend(((width - 1) | (height - 1) << 14 | 1 << 28).to_le_bytes());
    webp(b"VP8L", &data)
}

/// An extended WebP's `VP8X` chunk (30 bytes), with its alpha flag set.
/// Sides are 1 or more: the header holds each less one.
pub fn webp_extended(width: u32, height: u32) -> Vec<u8> {
    let mut data = vec![0x10, 0, 0, 0];
    data.extend(&(width - 1).to_le_bytes()[..3]);
    data.extend(&(height - 1).to_le_bytes()[..3]);
    webp(b"VP8X", &data)
}

fn webp(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let padded = data.len().next_multiple_of(2);
    let mut out = b"RIFF".to_vec();
    out.extend((12 + padded as u32).to_le_bytes());
    out.extend(b"WEBP");
    out.extend(kind);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out.resize(20 + padded, 0);
    out
}
