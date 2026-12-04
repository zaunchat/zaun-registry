//! Valid and adversarial pictures. The valid WebP files are committed inputs (made once with
//! ImageMagick); everything else is built here.

#![allow(dead_code)]

use super::cases::{Case, File, case_with};
use super::png;

const DIR: &str = "adversarial/media";

/// The committed valid WebP files.
pub struct WebpInputs {
    /// 64×64 lossless (`VP8L`).
    pub icon: Vec<u8>,
    /// 320×180 lossy (`VP8 `).
    pub screenshot: Vec<u8>,
}

/// Fake EXIF with a GPS tag, as a phone writes it (TIFF header, one IFD entry).
const EXIF: &[u8] = b"MM\0\x2a\0\0\0\x08\0\x01\x88\x25\0\x04\0\0\0\x01\0\0\0\0\0\0\0\0";

/// Generated valid pictures.
pub fn valid() -> Vec<File> {
    vec![
        ("valid/media/icon.png".to_owned(), png::gray(64, 64, &[])),
        (
            "valid/media/screenshot.png".to_owned(),
            png::gray(128, 72, &[]),
        ),
        (
            "valid/media/exif-location.png".to_owned(),
            png::gray(64, 64, &[(b"eXIf", EXIF)]),
        ),
    ]
}

/// A RIFF/WEBP file from chunks (each padded to even length).
fn riff(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut body = b"WEBP".to_vec();
    for (kind, data) in chunks {
        body.extend_from_slice(*kind);
        body.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
        body.extend_from_slice(data);
        if data.len() % 2 == 1 {
            body.push(0);
        }
    }
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
    out.extend(body);
    out
}

/// An animated WebP: a `VP8X` canvas of 64×64 with the animation flag, `ANIM`, and one
/// `ANMF` frame holding the lossless icon's image data.
fn animated_webp(icon: &[u8]) -> Vec<u8> {
    let vp8x = [0x02, 0, 0, 0, 63, 0, 0, 63, 0, 0];
    let anim = [0, 0, 0, 0, 0, 0];
    let mut anmf = vec![0, 0, 0, 0, 0, 0, 63, 0, 0, 63, 0, 0, 100, 0, 0, 0];
    anmf.extend_from_slice(&icon[12..]);
    riff(&[(b"VP8X", &vp8x), (b"ANIM", &anim), (b"ANMF", &anmf)])
}

/// Every media case.
pub fn cases(webp: &WebpInputs) -> Vec<Case> {
    let icon = png::gray(64, 64, &[]);
    let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"64\" height=\"64\"><script>alert(1)</script></svg>\n".to_vec();
    let mut bad_crc = icon.clone();
    bad_crc[29] ^= 0x01; // the IHDR CRC
    let d = |name: &str| format!("{DIR}/{name}");
    let icon_role = "role = \"icon\"\n";
    let pic_role = "role = \"picture\"\n";
    vec![
        case_with(
            &d("svg-icon"),
            "icon.svg",
            svg.clone(),
            "E-MEDIA",
            "SVG is never accepted.",
            icon_role,
        ),
        case_with(
            &d("svg-named-png"),
            "icon.png",
            svg,
            "E-MEDIA",
            "An SVG file named .png.",
            icon_role,
        ),
        case_with(
            &d("polyglot-png-html"),
            "icon.png",
            [icon.as_slice(), b"<html><script>alert(1)</script></html>"].concat(),
            "E-MEDIA",
            "A PNG that is also an HTML page.",
            icon_role,
        ),
        case_with(
            &d("polyglot-png-zip"),
            "icon.png",
            [icon.as_slice(), b"PK\x03\x04\x14\0\0\0\0\0"].concat(),
            "E-MEDIA",
            "A PNG with a ZIP archive appended.",
            icon_role,
        ),
        case_with(
            &d("script-in-text-chunk"),
            "icon.png",
            png::gray(64, 64, &[(b"tEXt", b"Comment\0<script>alert(1)</script>")]),
            "E-MEDIA",
            "Markup hidden in a PNG text chunk.",
            icon_role,
        ),
        case_with(
            &d("webp-named-png"),
            "icon.png",
            webp.icon.clone(),
            "E-MEDIA",
            "The magic bytes say WebP, the name says PNG.",
            icon_role,
        ),
        case_with(
            &d("gif-named-png"),
            "icon.png",
            b"GIF89a\x40\0\x40\0\0\0\0;".to_vec(),
            "E-MEDIA",
            "A GIF is not accepted.",
            icon_role,
        ),
        case_with(
            &d("decompression-bomb"),
            "shot.png",
            png::claims(50_000, 50_000),
            "E-MEDIA",
            "A tiny file whose header claims 50000x50000 pixels.",
            pic_role,
        ),
        case_with(
            &d("icon-not-square"),
            "icon.png",
            png::gray(64, 32, &[]),
            "E-MEDIA",
            "Icons are square.",
            icon_role,
        ),
        case_with(
            &d("icon-too-small"),
            "icon.png",
            png::gray(16, 16, &[]),
            "E-MEDIA",
            "Icons are at least 64 px.",
            icon_role,
        ),
        case_with(
            &d("animated-png"),
            "icon.png",
            png::gray(64, 64, &[(b"acTL", &[0, 0, 0, 1, 0, 0, 0, 0])]),
            "E-MEDIA",
            "Animated pictures are refused.",
            icon_role,
        ),
        case_with(
            &d("animated-webp"),
            "icon.webp",
            animated_webp(&webp.icon),
            "E-MEDIA",
            "Animated pictures are refused.",
            icon_role,
        ),
        case_with(
            &d("bad-crc"),
            "icon.png",
            bad_crc,
            "E-MEDIA",
            "A chunk's CRC does not match.",
            icon_role,
        ),
        case_with(
            &d("truncated-png"),
            "icon.png",
            icon[..icon.len() - 6].to_vec(),
            "E-MEDIA",
            "The file ends inside IEND.",
            icon_role,
        ),
        case_with(
            &d("webp-trailing-bytes"),
            "shot.webp",
            [webp.screenshot.as_slice(), b"\0\0\0\0"].concat(),
            "E-MEDIA",
            "Bytes follow the RIFF container.",
            pic_role,
        ),
        case_with(
            &d("oversized-icon"),
            "icon.png",
            icon,
            "E-LIMIT",
            "The icon is over the byte cap (lowered here to keep the fixture small).",
            "role = \"icon\"\nmax_bytes = 1024\n",
        ),
    ]
}
