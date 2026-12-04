//! Telling what a file is from its name and its bytes, before any parsing.

use super::{ImageFormat, png, refuse};
use crate::error::Diagnostic;

/// The format a picture path names.
pub(super) fn format_of(path: &str) -> Result<ImageFormat, Diagnostic> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".png") {
        Ok(ImageFormat::Png)
    } else if lower.ends_with(".webp") {
        Ok(ImageFormat::Webp)
    } else {
        Err(refuse(format!(
            "{path}: pictures must be .webp or .png (never SVG)"
        )))
    }
}

/// The format the leading bytes show.
pub(super) fn sniff(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(png::SIGNATURE) {
        Some(ImageFormat::Png)
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some(ImageFormat::Webp)
    } else {
        None
    }
}

/// Markup that would let a browser read text as a document, matched case-insensitively.
/// It is looked for only where text is expected (the head of a file that is not a picture,
/// PNG text chunks): compressed pixels match short markers by chance. `<?xml` is left out
/// because XMP metadata is XML.
const MARKUP: [&str; 7] = [
    "<svg",
    "<!doctype",
    "<html",
    "<script",
    "<iframe",
    "<body",
    "<!entity",
];

/// The first markup marker anywhere in `bytes`.
pub(crate) fn markup(bytes: &[u8]) -> Option<&'static str> {
    MARKUP.into_iter().find(|m| {
        bytes
            .windows(m.len())
            .any(|w| w.eq_ignore_ascii_case(m.as_bytes()))
    })
}
