//! WebP structure, without decoding: a RIFF size that is exactly the file's, every chunk
//! inside it, and the dimensions of the one still image (`VP8 `, `VP8L`, or a `VP8X`
//! canvas whose image has the same size).

use super::Header;
use super::sniff::markup;

fn le(b: &[u8], at: usize, n: usize) -> Result<u32, String> {
    let s = b.get(at..at + n).ok_or("cut short")?;
    Ok(s.iter()
        .rev()
        .fold(0u32, |acc, x| (acc << 8) | u32::from(*x)))
}

/// One chunk: its four-character code and data.
struct Chunk<'a> {
    kind: &'a [u8],
    data: &'a [u8],
}

/// Splits the RIFF payload into chunks, each padded to an even length.
fn chunks(bytes: &[u8]) -> Result<Vec<Chunk<'_>>, String> {
    let riff = usize::try_from(le(bytes, 4, 4)?).map_err(|_| "RIFF size")?;
    if riff.checked_add(8) != Some(bytes.len()) {
        return Err("the RIFF size is not the file's size".to_owned());
    }
    let mut out = Vec::new();
    let mut at = 12;
    while at < bytes.len() {
        let kind = bytes.get(at..at + 4).ok_or("cut short")?;
        let len = usize::try_from(le(bytes, at + 4, 4)?).map_err(|_| "chunk size")?;
        let end = at.checked_add(8 + len).ok_or("a chunk is too long")?;
        let data = bytes.get(at + 8..end).ok_or("a chunk runs past the end")?;
        out.push(Chunk { kind, data });
        at = end + (len & 1);
    }
    if at != bytes.len() {
        return Err("the last chunk's padding is missing".to_owned());
    }
    Ok(out)
}

/// Width and height of a lossy `VP8 ` key frame.
fn vp8(d: &[u8]) -> Result<(u32, u32), String> {
    let key_frame = d.first().is_some_and(|b| b & 1 == 0);
    if !key_frame || d.get(3..6) != Some(&[0x9d, 0x01, 0x2a]) {
        return Err("VP8 data is not a key frame".to_owned());
    }
    Ok((le(d, 6, 2)? & 0x3fff, le(d, 8, 2)? & 0x3fff))
}

/// Width and height of a lossless `VP8L` image.
fn vp8l(d: &[u8]) -> Result<(u32, u32), String> {
    let bits = le(d, 1, 4)?;
    if d.first() != Some(&0x2f) || bits >> 29 != 0 {
        return Err("VP8L data has a bad signature or version".to_owned());
    }
    Ok(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
}

/// The dimensions of a still image chunk, if `c` is one.
fn image(c: &Chunk<'_>) -> Option<Result<(u32, u32), String>> {
    match c.kind {
        b"VP8 " => Some(vp8(c.data)),
        b"VP8L" => Some(vp8l(c.data)),
        _ => None,
    }
}

/// Walks a WebP file.
pub(crate) fn parse(bytes: &[u8]) -> Result<Header, String> {
    let all = chunks(bytes)?;
    let pixels = |k: &[u8]| matches!(k, b"VP8 " | b"VP8L" | b"ALPH" | b"ANMF");
    if let Some(c) = all
        .iter()
        .find(|c| !pixels(c.kind) && markup(c.data).is_some())
    {
        let kind = String::from_utf8_lossy(c.kind);
        return Err(format!("chunk {kind} holds HTML or SVG markup"));
    }
    let first = all.first().ok_or("there is no chunk")?;
    if first.kind != b"VP8X" {
        let size = image(first).ok_or("the first chunk is not VP8, VP8L or VP8X")??;
        if all.len() != 1 {
            return Err("a simple WebP file has exactly one chunk".to_owned());
        }
        return Ok(Header {
            width: size.0,
            height: size.1,
            animated: false,
            metadata: false,
        });
    }
    let flags = *first.data.first().ok_or("VP8X is cut short")?;
    let canvas = (le(first.data, 4, 3)? + 1, le(first.data, 7, 3)? + 1);
    let animated = flags & 0x02 != 0 || all.iter().any(|c| matches!(c.kind, b"ANIM" | b"ANMF"));
    let metadata = flags & 0x0c != 0 || all.iter().any(|c| matches!(c.kind, b"EXIF" | b"XMP "));
    if all.iter().skip(1).any(|c| c.kind == b"VP8X") {
        return Err("VP8X appears twice".to_owned());
    }
    let images: Vec<_> = all.iter().filter_map(image).collect::<Result<_, _>>()?;
    if !animated && images != [canvas] {
        return Err("the image is missing, repeated, or not the canvas size".to_owned());
    }
    Ok(Header {
        width: canvas.0,
        height: canvas.1,
        animated,
        metadata,
    })
}
