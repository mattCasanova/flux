//! Captured frames — the pixels of one rendered frame, plus a PNG
//! writer so they can be looked at.
//!
//! [`Renderer::capture`](crate::Renderer::capture) fills a [`Frame`].
//! Tests assert on single pixels (`frame.pixel(x, y)`); the snapshot
//! example writes whole frames to disk.
//!
//! The PNG encoder is deliberately tiny and dependency-free: 8-bit
//! RGBA, no filtering, and "stored" (uncompressed) deflate blocks.
//! Files are large but valid everywhere, and Flux needs no image crate.

use flux_types::num;
use std::io::Write;
use std::path::Path;

/// One rendered frame: tightly packed RGBA, row 0 at the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The pixels: 4 bytes each, `width * height * 4` in all, left to
    /// right within a row.
    pub rgba: Vec<u8>,
}

impl Frame {
    /// The `[r, g, b, a]` at pixel (`x`, `y`).
    ///
    /// A pixel that is not there reads as all zeros, with an error
    /// in the log: one outside the frame, or one a frame that holds
    /// fewer bytes than its size says does not have (a hand-built
    /// frame; `Renderer::capture` never makes one). No drawn pixel
    /// is all zeros (a frame is opaque), so a test that asks for one
    /// still fails.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        if x >= self.width || y >= self.height {
            log::error!(
                "pixel ({x}, {y}) is outside a {}x{} frame",
                self.width,
                self.height
            );
            return [0; 4];
        }
        let (pixels, _) = self.rgba.as_chunks::<4>();
        let at = num::usize_from_u32(y) * num::usize_from_u32(self.width) + num::usize_from_u32(x);
        pixels.get(at).copied().unwrap_or_else(|| {
            log::error!(
                "pixel ({x}, {y}) of a {}x{} frame is pixel {at}, but the frame holds only {}",
                self.width,
                self.height,
                pixels.len()
            );
            [0; 4]
        })
    }

    /// Encode as a PNG file.
    ///
    /// # Errors
    ///
    /// On a frame that cannot be a picture: a zero dimension
    /// (PNG has no such image) or pixel data of the wrong length.
    /// `Renderer::capture` never builds one; a hand-built `Frame` that
    /// does is a bug at the call site.
    pub fn to_png(&self) -> std::io::Result<Vec<u8>> {
        let (width, height) = (self.width, self.height);
        let refused = |why: String| std::io::Error::new(std::io::ErrorKind::InvalidInput, why);
        if width == 0 || height == 0 {
            return Err(refused(format!("cannot encode a {width}x{height} frame")));
        }
        let expected = num::usize_from_u32(width) * num::usize_from_u32(height) * 4;
        if self.rgba.len() != expected {
            return Err(refused(format!(
                "frame is {width}x{height} but holds {} bytes",
                self.rgba.len()
            )));
        }
        // Scanlines: one filter byte (0 = none) then the row.
        let row_bytes = num::usize_from_u32(self.width) * 4;
        let mut raw = Vec::with_capacity((row_bytes + 1) * num::usize_from_u32(self.height));
        for row in self.rgba.chunks_exact(row_bytes) {
            raw.push(0);
            raw.extend_from_slice(row);
        }

        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&self.width.to_be_bytes());
        ihdr.extend_from_slice(&self.height.to_be_bytes());
        // 8 bits per channel, color type 6 (RGBA), default
        // compression / filter / interlace.
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);

        let mut png = Vec::with_capacity(raw.len() + raw.len() / 65_535 * 5 + 64);
        png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        write_chunk(&mut png, *b"IHDR", &ihdr);
        write_chunk(&mut png, *b"IDAT", &zlib_stored(&raw));
        write_chunk(&mut png, *b"IEND", &[]);
        Ok(png)
    }

    /// Write the frame to `path` as a PNG.
    ///
    /// # Errors
    ///
    /// If the frame cannot be a picture (see [`Self::to_png`]), or
    /// the file cannot be created or written. No file is made for a
    /// frame that cannot be encoded.
    pub fn write_png(&self, path: &Path) -> std::io::Result<()> {
        let png = self.to_png()?;
        let mut file = std::fs::File::create(path)?;
        file.write_all(&png)
    }
}

fn write_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&num::u32_from_usize(data.len()).to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    // The checksum covers the kind and the data, not the length.
    let crc = crc32_more(crc32_more(CRC_START, &kind), data);
    out.extend_from_slice(&(!crc).to_be_bytes());
}

/// A zlib stream that stores `data` uncompressed.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    const MAX_BLOCK: usize = 65_535;
    let mut out = Vec::with_capacity(data.len() + data.len() / MAX_BLOCK * 5 + 16);
    out.extend_from_slice(&[0x78, 0x01]);
    let mut blocks = data.chunks(MAX_BLOCK).peekable();
    if blocks.peek().is_none() {
        // Empty input still needs one final (empty) block.
        out.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    }
    while let Some(block) = blocks.next() {
        let last = blocks.peek().is_none();
        let len = num::u16_from_usize(block.len());
        out.push(u8::from(last));
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

/// What a CRC-32 is before its first byte.
const CRC_START: u32 = 0xffff_ffff;

/// A CRC-32 carried on over `data`: start from [`CRC_START`], and
/// flip every bit of the last result to get the checksum.
fn crc32_more(mut crc: u32, data: &[u8]) -> u32 {
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    crc
}

fn adler32(data: &[u8]) -> u32 {
    const MODULUS: u32 = 65_521;
    let (mut a, mut b) = (1u32, 0u32);
    // 5552 is the most bytes that cannot overflow u32 before a modulo.
    for chunk in data.chunks(5552) {
        for &byte in chunk {
            a += u32::from(byte);
            b += a;
        }
        a %= MODULUS;
        b %= MODULUS;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The CRC-32 of `data`, whole.
    fn crc32(data: &[u8]) -> u32 {
        !crc32_more(CRC_START, data)
    }

    #[test]
    fn checksums_match_published_vectors() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
        assert_eq!(adler32(b""), 1);
    }

    #[test]
    fn pixel_reads_row_major_rgba() {
        let frame = Frame {
            width: 2,
            height: 2,
            rgba: (0u8..16).collect(),
        };
        assert_eq!(frame.pixel(0, 0), [0, 1, 2, 3]);
        assert_eq!(frame.pixel(1, 0), [4, 5, 6, 7]);
        assert_eq!(frame.pixel(0, 1), [8, 9, 10, 11]);
    }

    /// Walk the file the way a decoder does: signature, then chunks
    /// whose lengths and CRCs must hold, then un-store the zlib
    /// stream and get the scanlines back.
    #[test]
    fn png_is_structurally_valid_and_round_trips() {
        let frame = Frame {
            width: 3,
            height: 2,
            rgba: (0u8..24).collect(),
        };
        let png = frame.to_png().unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");

        let mut at = 8;
        let mut chunks: Vec<(String, Vec<u8>)> = Vec::new();
        while at < png.len() {
            let len = num::usize_from_u32(u32::from_be_bytes(png[at..at + 4].try_into().unwrap()));
            let body = &png[at + 4..at + 8 + len];
            let crc = u32::from_be_bytes(png[at + 8 + len..at + 12 + len].try_into().unwrap());
            assert_eq!(crc, crc32(body), "chunk CRC");
            chunks.push((
                String::from_utf8(body[..4].to_vec()).unwrap(),
                body[4..].to_vec(),
            ));
            at += 12 + len;
        }
        let kinds: Vec<&str> = chunks.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(kinds, ["IHDR", "IDAT", "IEND"]);
        assert_eq!(chunks[0].1, [0, 0, 0, 3, 0, 0, 0, 2, 8, 6, 0, 0, 0]);

        let z = &chunks[1].1;
        assert_eq!(&z[..2], [0x78, 0x01]);
        assert_eq!(
            (u16::from(z[0]) << 8 | u16::from(z[1])) % 31,
            0,
            "zlib header check"
        );
        assert_eq!(z[2], 1, "single final stored block");
        let len = u16::from_le_bytes([z[3], z[4]]);
        assert_eq!(!len, u16::from_le_bytes([z[5], z[6]]));
        let raw = &z[7..7 + usize::from(len)];
        assert_eq!(
            u32::from_be_bytes(z[7 + usize::from(len)..].try_into().unwrap()),
            adler32(raw)
        );
        let mut expected = vec![0u8];
        expected.extend(0u8..12);
        expected.push(0);
        expected.extend(12u8..24);
        assert_eq!(raw, expected);
    }

    #[test]
    fn zero_width_frame_is_refused_loudly() {
        let frame = Frame {
            width: 0,
            height: 4,
            rgba: Vec::new(),
        };
        let refused = frame.to_png().unwrap_err();
        assert_eq!(refused.to_string(), "cannot encode a 0x4 frame");
    }

    #[test]
    fn short_pixel_data_is_refused_loudly() {
        let frame = Frame {
            width: 1,
            height: 1,
            rgba: vec![0; 3],
        };
        let refused = frame.to_png().unwrap_err();
        assert_eq!(refused.to_string(), "frame is 1x1 but holds 3 bytes");
        // And no file is left behind for it.
        let dir = std::env::temp_dir().join(format!("flux-capture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("short.png");
        assert!(frame.write_png(&path).is_err());
        assert!(!path.exists());
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn a_pixel_outside_the_frame_reads_as_zeros() {
        let frame = Frame {
            width: 2,
            height: 2,
            rgba: vec![9; 16],
        };
        assert_eq!(frame.pixel(1, 1), [9; 4]);
        // (2, 0) would be pixel 2 of the data, which is there: it
        // is refused by its coordinate, not by a missing byte.
        assert_eq!(frame.pixel(2, 0), [0; 4]);
        assert_eq!(frame.pixel(0, 2), [0; 4]);
    }

    /// More than one stored block (rows * (1 + width * 4) > 65535).
    #[test]
    fn large_frames_split_into_stored_blocks() {
        let frame = Frame {
            width: 200,
            height: 100,
            rgba: vec![7; 200 * 100 * 4],
        };
        let raw_len = (200 * 4 + 1) * 100;
        let z = zlib_stored(&vec![0u8; raw_len]);
        assert_eq!(z.len(), 2 + raw_len + 5 * raw_len.div_ceil(65_535) + 4);
        assert_eq!(z[2], 0, "first block is not final");
        assert!(frame.to_png().unwrap().len() > raw_len);
    }
}
