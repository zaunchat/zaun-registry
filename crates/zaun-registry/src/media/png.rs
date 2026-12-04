//! PNG structure, without inflating: the signature, `IHDR` first, every chunk's length and
//! CRC, at least one run of `IDAT`, and an `IEND` that ends the file. Compressed text
//! (`zTXt`, and `iTXt` with its compression flag set) is refused, since it would hide markup
//! from the scan; an `iCCP` colour profile is compressed too and is allowed but not scanned
//! (the site re-encodes pictures).

use super::Header;
use super::sniff::markup;

/// The eight bytes every PNG file starts with.
pub(crate) const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// Largest chunk length the PNG format allows.
const CHUNK_MAX: u32 = (1 << 31) - 1;

/// Chunks that carry metadata the site strips (`zTXt` is refused before this is asked).
const METADATA: [&[u8; 4]; 3] = [b"eXIf", b"tEXt", b"iTXt"];

/// Whether an `iTXt` chunk's compression flag (the byte after its keyword) is set.
fn itxt_compressed(data: &[u8]) -> bool {
    data.iter()
        .position(|b| *b == 0)
        .and_then(|nul| data.get(nul + 1))
        .is_none_or(|flag| *flag != 0)
}

/// CRC-32 (ISO 3309, as PNG uses it) of `parts` in order.
fn crc32(parts: &[&[u8]]) -> u32 {
    let mut crc = u32::MAX;
    for b in parts.iter().flat_map(|p| p.iter()) {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn be32(b: &[u8], at: usize) -> Result<u32, String> {
    b.get(at..at + 4)
        .and_then(|s| s.try_into().ok())
        .map(u32::from_be_bytes)
        .ok_or_else(|| "cut short".to_owned())
}

/// Checks `IHDR`'s 13 bytes; returns width and height.
fn ihdr(data: &[u8]) -> Result<(u32, u32), String> {
    if data.len() != 13 {
        return Err("IHDR is not 13 bytes".to_owned());
    }
    let (width, height) = (be32(data, 0)?, be32(data, 4)?);
    if width == 0 || height == 0 || width > CHUNK_MAX || height > CHUNK_MAX {
        return Err("the dimensions are out of range".to_owned());
    }
    let (depth, color) = (data[8], data[9]);
    let depth_ok = match color {
        0 => matches!(depth, 1 | 2 | 4 | 8 | 16),
        3 => matches!(depth, 1 | 2 | 4 | 8),
        2 | 4 | 6 => matches!(depth, 8 | 16),
        _ => false,
    };
    if !depth_ok || data[10] != 0 || data[11] != 0 || data[12] > 1 {
        return Err("IHDR has an invalid colour type, depth or method".to_owned());
    }
    Ok((width, height))
}

/// Walks every chunk of a PNG file.
pub(crate) fn parse(bytes: &[u8]) -> Result<Header, String> {
    let mut at = SIGNATURE.len();
    let (mut size, mut color) = (None, 0u8);
    let (mut animated, mut metadata, mut plte) = (false, false, false);
    // 0: no IDAT yet, 1: inside the IDAT run, 2: after it.
    let mut idat = 0u8;
    loop {
        let len = be32(bytes, at)?;
        if len > CHUNK_MAX {
            return Err("a chunk is longer than PNG allows".to_owned());
        }
        let len = usize::try_from(len).map_err(|_| "a chunk is too long".to_owned())?;
        let kind = bytes.get(at + 4..at + 8).ok_or("cut short")?;
        let data_end = at.checked_add(8 + len).ok_or("a chunk is too long")?;
        let data = bytes
            .get(at + 8..data_end)
            .ok_or("a chunk runs past the end")?;
        if be32(bytes, data_end)? != crc32(&[kind, data]) {
            return Err(format!(
                "chunk {} has a bad CRC",
                String::from_utf8_lossy(kind)
            ));
        }
        at = data_end + 4;
        if !kind.iter().all(u8::is_ascii_alphabetic) {
            return Err("a chunk type is not four letters".to_owned());
        }
        if size.is_none() {
            if kind != b"IHDR" {
                return Err("the first chunk is not IHDR".to_owned());
            }
            size = Some(ihdr(data)?);
            color = data[9];
            continue;
        }
        if idat == 1 && kind != b"IDAT" {
            idat = 2;
        }
        match kind {
            b"IHDR" => return Err("IHDR appears twice".to_owned()),
            b"PLTE" => plte = true,
            b"IDAT" if idat == 2 => return Err("the IDAT chunks are not consecutive".to_owned()),
            b"IDAT" => idat = 1,
            b"acTL" | b"fcTL" | b"fdAT" => animated = true,
            b"IEND" if data.is_empty() => break,
            b"IEND" => return Err("IEND is not empty".to_owned()),
            b"zTXt" => return Err("compressed text (zTXt) is not accepted".to_owned()),
            b"iTXt" if itxt_compressed(data) => {
                return Err("compressed text (iTXt) is not accepted".to_owned());
            }
            // Every uncompressed chunk that holds no pixels is searched for markup; iCCP is
            // compressed and is not inflated here.
            k if k != b"iCCP" && markup(data).is_some() => {
                return Err(format!(
                    "chunk {} holds HTML or SVG markup",
                    String::from_utf8_lossy(k)
                ));
            }
            k if METADATA.iter().any(|m| m.as_slice() == k) => metadata = true,
            k if k[0].is_ascii_uppercase() => {
                return Err(format!(
                    "unknown critical chunk {}",
                    String::from_utf8_lossy(k)
                ));
            }
            _ => {}
        }
    }
    if at != bytes.len() {
        return Err(format!("{} bytes follow IEND", bytes.len() - at));
    }
    if idat == 0 || (color == 3 && !plte) {
        return Err("image data or its palette is missing".to_owned());
    }
    let (width, height) = size.ok_or("IHDR is missing")?;
    Ok(Header {
        width,
        height,
        animated,
        metadata,
    })
}
