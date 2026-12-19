use std::io;

use flux_math::num::usize_from_u32;

// 8-bit RGBA, no filtering, and "stored" (uncompressed) deflate blocks:
// a large file, but valid everywhere, and no image crate.
pub(crate) fn encode(width: u32, height: u32, rgba: &[u8]) -> io::Result<Vec<u8>> {
    if width == 0 || height == 0 {
        return Err(refused(format!("a PNG cannot be {width}x{height}")));
    }
    let row_bytes = usize_from_u32(width) * 4;
    // Each row starts with its filter: 0, none.
    let mut rows = Vec::with_capacity((row_bytes + 1) * usize_from_u32(height));
    for row in rgba.chunks_exact(row_bytes) {
        rows.push(0);
        rows.extend_from_slice(row);
    }
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    // 8 bits a channel, color type 6 (RGBA), then the default
    // compression, filter and interlace.
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut png = Vec::with_capacity(rows.len() + rows.len() / MAX_BLOCK * 5 + 64);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    write_chunk(&mut png, *b"IHDR", &header)?;
    write_chunk(&mut png, *b"IDAT", &zlib_stored(&rows)?)?;
    write_chunk(&mut png, *b"IEND", &[])?;
    Ok(png)
}

const MAX_BLOCK: usize = 65_535;
const CRC_START: u32 = 0xffff_ffff;

fn refused(why: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, why)
}

fn write_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) -> io::Result<()> {
    let length = u32::try_from(data.len())
        .map_err(|error| refused(format!("a PNG chunk of {} bytes: {error}", data.len())))?;
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    // The checksum covers the kind and the data, not the length.
    let crc = crc32_more(crc32_more(CRC_START, &kind), data);
    out.extend_from_slice(&(!crc).to_be_bytes());
    Ok(())
}

fn zlib_stored(data: &[u8]) -> io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len() + data.len() / MAX_BLOCK * 5 + 16);
    // Deflate with a 32K window; the two bytes divide by 31, as zlib asks.
    out.extend_from_slice(&[0x78, 0x01]);
    let mut blocks = data.chunks(MAX_BLOCK).peekable();
    if blocks.peek().is_none() {
        // Even no data needs one final, empty block.
        out.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    }
    while let Some(block) = blocks.next() {
        let last = blocks.peek().is_none();
        let length = u16::try_from(block.len()).map_err(|error| {
            refused(format!("a stored block of {} bytes: {error}", block.len()))
        })?;
        out.push(u8::from(last));
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(&(!length).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    Ok(out)
}

// Carried on over `data` from CRC_START; flip every bit of the last
// result to get the checksum.
fn crc32_more(mut crc: u32, data: &[u8]) -> u32 {
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0_u8..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1_u32) ^ (0xedb8_8320 & mask);
        }
    }
    crc
}

fn adler32(data: &[u8]) -> u32 {
    const MODULUS: u32 = 65_521;
    let (mut low, mut high) = (1_u32, 0_u32);
    // 5552 bytes is the most that cannot overflow a u32 before the modulo.
    for chunk in data.chunks(5552) {
        for &byte in chunk {
            low += u32::from(byte);
            high += low;
        }
        low %= MODULUS;
        high %= MODULUS;
    }
    (high << 16) | low
}

#[cfg(test)]
mod tests {
    use super::{CRC_START, adler32, crc32_more, encode, zlib_stored};
    use flux_math::num::usize_from_u32;

    fn crc32(data: &[u8]) -> u32 {
        !crc32_more(CRC_START, data)
    }

    #[test]
    fn checksums_match_their_published_values() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
        assert_eq!(adler32(b""), 1);
    }

    // Read the file as a decoder does: the signature, then chunks whose
    // lengths and checksums must hold, then the rows out of the zlib
    // stream.
    #[test]
    fn a_png_reads_back_to_the_pixels_it_was_made_from() {
        let png = encode(3, 2, &(0_u8..24).collect::<Vec<_>>()).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let mut at = 8;
        let mut chunks: Vec<(String, Vec<u8>)> = Vec::new();
        while at < png.len() {
            let length = usize_from_u32(u32::from_be_bytes(png[at..at + 4].try_into().unwrap()));
            let body = &png[at + 4..at + 8 + length];
            let crc =
                u32::from_be_bytes(png[at + 8 + length..at + 12 + length].try_into().unwrap());
            assert_eq!(crc, crc32(body), "chunk checksum");
            chunks.push((
                String::from_utf8(body[..4].to_vec()).unwrap(),
                body[4..].to_vec(),
            ));
            at += 12 + length;
        }
        let kinds: Vec<&str> = chunks.iter().map(|(kind, _)| kind.as_str()).collect();
        assert_eq!(kinds, ["IHDR", "IDAT", "IEND"]);
        assert_eq!(chunks[0].1, [0, 0, 0, 3, 0, 0, 0, 2, 8, 6, 0, 0, 0]);
        let zlib = &chunks[1].1;
        assert_eq!(
            u16::from_be_bytes([zlib[0], zlib[1]]) % 31,
            0,
            "zlib header"
        );
        assert_eq!(zlib[2], 1, "one final stored block");
        let length = u16::from_le_bytes([zlib[3], zlib[4]]);
        assert_eq!(!length, u16::from_le_bytes([zlib[5], zlib[6]]));
        let rows = &zlib[7..7 + usize::from(length)];
        assert_eq!(
            u32::from_be_bytes(zlib[7 + usize::from(length)..].try_into().unwrap()),
            adler32(rows)
        );
        let mut expected = vec![0_u8];
        expected.extend(0_u8..12);
        expected.push(0);
        expected.extend(12_u8..24);
        assert_eq!(rows, expected);
    }

    #[test]
    fn a_frame_with_no_width_is_refused() {
        let refused = encode(0, 4, &[]).unwrap_err();
        assert_eq!(refused.to_string(), "a PNG cannot be 0x4");
    }

    #[test]
    fn more_than_64k_of_rows_splits_into_blocks() {
        let rows = vec![0_u8; (200 * 4 + 1) * 100];
        let zlib = zlib_stored(&rows).unwrap();
        assert_eq!(
            zlib.len(),
            2 + rows.len() + 5 * rows.len().div_ceil(65_535) + 4
        );
        assert_eq!(zlib[2], 0, "the first block is not the last");
    }
}
