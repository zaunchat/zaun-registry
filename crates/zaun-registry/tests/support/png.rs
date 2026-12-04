//! Small, really decodable PNG files: grayscale, 8 bits, zlib "stored" blocks (no
//! compression), with optional extra chunks before the image data.

#![allow(dead_code)]

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for b in bytes {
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

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for x in bytes {
        a = (a + u32::from(*x)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

/// One chunk: length, type, data, CRC.
pub fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut covered = kind.to_vec();
    covered.extend_from_slice(data);
    out.extend_from_slice(&crc32(&covered).to_be_bytes());
    out
}

/// zlib with stored blocks.
fn zlib(raw: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = if raw.is_empty() {
        vec![&[]]
    } else {
        raw.chunks(65_535).collect()
    };
    for (i, block) in blocks.iter().enumerate() {
        out.push(u8::from(i + 1 == blocks.len()));
        let len = u16::try_from(block.len()).unwrap();
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

/// IHDR data for an 8-bit grayscale image.
pub fn ihdr(width: u32, height: u32) -> Vec<u8> {
    let mut d = width.to_be_bytes().to_vec();
    d.extend_from_slice(&height.to_be_bytes());
    d.extend_from_slice(&[8, 0, 0, 0, 0]);
    d
}

/// A `width`×`height` gray gradient with `extra` chunks before IDAT.
pub fn gray(width: u32, height: u32, extra: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut raw = Vec::new();
    for y in 0..height {
        raw.push(0);
        raw.extend((0..width).map(|x| u8::try_from((x + y) % 256).unwrap()));
    }
    with_idat(&ihdr(width, height), extra, &zlib(&raw))
}

/// A `width`×`height` image whose pixels repeat `pattern` (stored uncompressed, so the
/// pattern appears in the file as is).
pub fn pattern(width: u32, height: u32, pattern: &[u8]) -> Vec<u8> {
    let mut raw = Vec::new();
    for _ in 0..height {
        raw.push(0);
        raw.extend(
            pattern
                .iter()
                .copied()
                .cycle()
                .take(usize::try_from(width).unwrap()),
        );
    }
    with_idat(&ihdr(width, height), &[], &zlib(&raw))
}

/// A PNG whose header claims `width`×`height` but holds one empty row of data: what a
/// decompression bomb looks like from its header.
pub fn claims(width: u32, height: u32) -> Vec<u8> {
    with_idat(&ihdr(width, height), &[], &zlib(&[]))
}

fn with_idat(ihdr: &[u8], extra: &[(&[u8; 4], &[u8])], idat: &[u8]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend(chunk(b"IHDR", ihdr));
    for (kind, data) in extra {
        out.extend(chunk(kind, data));
    }
    out.extend(chunk(b"IDAT", idat));
    out.extend(chunk(b"IEND", &[]));
    out
}
