//! Metadata out of published pictures before the site serves them. A PNG or WebP can carry
//! text, EXIF (a camera's location, say) and XMP that the publisher may not know is there; the
//! site serves its own copy without them. Only chunks that draw the picture are kept, so the
//! pixels and size are unchanged. The registry's signed digest covers the file as published;
//! the served copy is this stripped one.
//!
//! PNG keeps `IHDR PLTE IDAT IEND tRNS gAMA cHRM sRGB sBIT pHYs` (and the animation chunks
//! `acTL fcTL fdAT`). WebP keeps `VP8 VP8L VP8X ALPH ANIM ANMF`, with the ICC, EXIF and XMP
//! flags of `VP8X` cleared. A colour profile (`iCCP`, `ICCP`) is dropped too: its name is text.

use zaun_registry::media::ImageFormat;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_KEEP: [&[u8; 4]; 13] = [
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"sBIT", b"pHYs",
    b"acTL", b"fcTL", b"fdAT",
];
const WEBP_KEEP: [&[u8; 4]; 6] = [b"VP8 ", b"VP8L", b"VP8X", b"ALPH", b"ANIM", b"ANMF"];
/// `VP8X` flags for an ICC profile, EXIF and XMP.
const VP8X_METADATA: u8 = 0x20 | 0x08 | 0x04;

/// `bytes` (already checked by `inspect_image`) without metadata chunks, or `None` when the
/// chunk structure does not parse.
#[must_use]
pub fn strip_metadata(format: ImageFormat, bytes: &[u8]) -> Option<Vec<u8>> {
    match format {
        ImageFormat::Png => strip_png(bytes),
        ImageFormat::Webp => strip_webp(bytes),
    }
}

fn be32(b: &[u8]) -> Option<usize> {
    Some(u32::from_be_bytes(b.get(..4)?.try_into().ok()?) as usize)
}

fn le32(b: &[u8]) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize)
}

fn strip_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut rest = bytes.strip_prefix(PNG_SIGNATURE)?;
    let mut out = PNG_SIGNATURE.to_vec();
    loop {
        let len = be32(rest)?;
        // length, type, data, CRC
        let whole = len.checked_add(12)?;
        let chunk = rest.get(..whole)?;
        let kind = chunk.get(4..8)?;
        if PNG_KEEP.iter().any(|k| k.as_slice() == kind) {
            out.extend_from_slice(chunk);
        }
        rest = rest.get(whole..)?;
        if kind == b"IEND" {
            return Some(out);
        }
    }
}

fn strip_webp(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WEBP" {
        return None;
    }
    let end = le32(bytes.get(4..)?)?.checked_add(8)?;
    let mut rest = bytes.get(12..end)?;
    let mut body = Vec::with_capacity(rest.len());
    while !rest.is_empty() {
        let len = le32(rest.get(4..)?)?;
        // fourcc, size, data, a pad byte when the size is odd
        let whole = len.checked_add(8 + (len & 1))?;
        let chunk = rest.get(..whole)?;
        let kind = chunk.get(..4)?;
        if WEBP_KEEP.iter().any(|k| k.as_slice() == kind) {
            let at = body.len();
            body.extend_from_slice(chunk);
            if kind == b"VP8X" {
                let flags = body.get_mut(at + 8)?;
                *flags &= !VP8X_METADATA;
            }
        }
        rest = rest.get(whole..)?;
    }
    let size = u32::try_from(body.len().checked_add(4)?).ok()?;
    let mut out = Vec::with_capacity(body.len() + 12);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(&body);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut c = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
        c.extend_from_slice(kind);
        c.extend_from_slice(data);
        c.extend_from_slice(&[0, 0, 0, 0]);
        c
    }

    fn webp_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut c = kind.to_vec();
        c.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
        c.extend_from_slice(data);
        if data.len() % 2 == 1 {
            c.push(0);
        }
        c
    }

    fn riff(chunks: &[Vec<u8>]) -> Vec<u8> {
        let body: Vec<u8> = chunks.concat();
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&u32::try_from(body.len() + 4).unwrap().to_le_bytes());
        out.extend_from_slice(b"WEBP");
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn png_loses_text_and_exif_and_keeps_pixels() {
        let ihdr = png_chunk(b"IHDR", &[0; 13]);
        let idat = png_chunk(b"IDAT", b"pixels");
        let iend = png_chunk(b"IEND", b"");
        let mut file = PNG_SIGNATURE.to_vec();
        for c in [
            &ihdr,
            &png_chunk(b"tEXt", b"Comment\0Taken at 51.5007,-0.1246"),
            &png_chunk(b"eXIf", b"MM\0*gps"),
            &png_chunk(b"zTXt", b"k\0\0zz"),
            &idat,
            &png_chunk(b"iTXt", b"x"),
            &iend,
        ] {
            file.extend_from_slice(c);
        }
        let out = strip_png(&file).unwrap();
        let want = [PNG_SIGNATURE.to_vec(), ihdr, idat, iend].concat();
        assert_eq!(out, want);
        assert!(!out.windows(7).any(|w| w == b"51.5007"));
    }

    #[test]
    fn webp_loses_exif_and_xmp_and_clears_their_flags() {
        let vp8x = webp_chunk(
            b"VP8X",
            &[0x20 | 0x10 | 0x08 | 0x04, 0, 0, 0, 1, 0, 0, 1, 0, 0],
        );
        let alph = webp_chunk(b"ALPH", b"abc");
        let vp8l = webp_chunk(b"VP8L", b"pixels!");
        let file = riff(&[
            vp8x,
            webp_chunk(b"ICCP", b"profile"),
            alph.clone(),
            vp8l.clone(),
            webp_chunk(b"EXIF", b"gps 51.5007"),
            webp_chunk(b"XMP ", b"<x/>"),
        ]);
        let out = strip_webp(&file).unwrap();
        let want = riff(&[
            webp_chunk(b"VP8X", &[0x10, 0, 0, 0, 1, 0, 0, 1, 0, 0]),
            alph,
            vp8l,
        ]);
        assert_eq!(out, want);
    }

    #[test]
    fn truncated_files_do_not_parse() {
        assert!(strip_png(&PNG_SIGNATURE[..4]).is_none());
        let mut png = PNG_SIGNATURE.to_vec();
        png.extend_from_slice(&png_chunk(b"IHDR", &[0; 13])[..10]);
        assert!(strip_png(&png).is_none());
        let mut webp = riff(&[webp_chunk(b"VP8L", b"pixels!")]);
        webp.truncate(webp.len() - 3);
        assert!(strip_webp(&webp).is_none());
    }
}
