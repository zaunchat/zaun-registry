//! Listing pictures: icons and screenshots. Only PNG and WebP are accepted, never SVG.
//!
//! The format comes from the file name, and the leading bytes must agree. The container is
//! walked without decoding any pixels: every PNG chunk and its CRC up to an `IEND` that ends
//! the file, or every WebP chunk inside a RIFF size that is the file's size. Nothing may
//! follow the image, and no HTML or SVG markup may sit in any chunk that holds no pixels,
//! so a file cannot also be an HTML, SVG or ZIP file (a polyglot). Compressed PNG text
//! (`zTXt`, and `iTXt` with its compression flag set) is refused; a PNG `iCCP` colour
//! profile is compressed too and is not inflated, so this is a first line only: the
//! marketplace re-encodes every picture before serving it (SEC-32). The dimensions are read
//! from the header and capped before anything decodes the image. Animated images are
//! refused: their frames multiply the pixels a decoder produces beyond what the header
//! shows.

mod png;
mod role;
mod sniff;
mod webp;

use role::check_size;
pub use role::{MediaLimits, MediaRole};
use sniff::{format_of, markup, sniff};

use crate::error::{Diagnostic, ErrorCode};

/// A picture format the registry accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    /// PNG.
    Png,
    /// WebP (lossy or lossless, still).
    Webp,
}

impl std::fmt::Display for ImageFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Png => "PNG",
            Self::Webp => "WebP",
        })
    }
}

/// What the header of an accepted picture says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageInfo {
    /// The format.
    pub format: ImageFormat,
    /// Width, pixels.
    pub width: u32,
    /// Height, pixels.
    pub height: u32,
    /// Whether it carries EXIF, XMP or text metadata. Accepted; the site re-encodes every
    /// picture and strips it.
    pub metadata: bool,
}

/// The header facts a container parser reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Header {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) animated: bool,
    pub(crate) metadata: bool,
}

fn refuse(message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(ErrorCode::Media, message)
}

/// Inspects the picture at `path` (its name gives the format) with the role's limits.
///
/// # Errors
/// `E-LIMIT` for a file over the byte cap; `E-MEDIA` for anything else.
pub fn inspect_image(path: &str, bytes: &[u8], role: MediaRole) -> Result<ImageInfo, Diagnostic> {
    inspect_image_with(path, bytes, &role.limits()).map_err(|d| d.in_file(path))
}

/// [`inspect_image`] with explicit limits.
///
/// # Errors
/// As [`inspect_image`].
pub fn inspect_image_with(
    path: &str,
    bytes: &[u8],
    limits: &MediaLimits,
) -> Result<ImageInfo, Diagnostic> {
    let named = format_of(path)?;
    if bytes.len() > limits.max_bytes {
        return Err(Diagnostic::error(
            ErrorCode::Limit,
            format!(
                "the picture is {} bytes; at most {}",
                bytes.len(),
                limits.max_bytes
            ),
        )
        .with_hint("Make the picture smaller or compress it harder."));
    }
    let Some(sniffed) = sniff(bytes) else {
        let head = bytes.get(..1024).unwrap_or(bytes);
        return Err(refuse(match markup(head) {
            Some(m) => format!("the file is markup ({m}), not a picture; SVG is never accepted"),
            None => "the file is not a PNG or WebP picture".to_owned(),
        }));
    };
    if sniffed != named {
        return Err(refuse(format!(
            "the file is {sniffed} but its name says {named}"
        )));
    }
    let header = match named {
        ImageFormat::Png => png::parse(bytes),
        ImageFormat::Webp => webp::parse(bytes),
    }
    .map_err(|why| refuse(format!("malformed {named}: {why}")))?;
    if header.animated {
        return Err(refuse("animated pictures are not accepted"));
    }
    check_size(&header, limits)?;
    Ok(ImageInfo {
        format: named,
        width: header.width,
        height: header.height,
        metadata: header.metadata,
    })
}
