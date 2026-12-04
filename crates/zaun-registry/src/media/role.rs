//! What a picture is for, and the limits that follow from it.

use super::{Header, refuse};
use crate::error::Diagnostic;
use crate::spec::limits::{ICON_BYTES_MAX, ICON_EDGE, PICTURE_BYTES_MAX, PICTURE_EDGE_MAX};

/// What a picture is for, which sets its limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaRole {
    /// The listing's icon: square, 64–1024 px, at most 256 KiB.
    Icon,
    /// A screenshot or preview picture: at most 2560 px a side and 1 MiB.
    Picture,
}

/// The limits one picture must meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaLimits {
    /// Largest file, bytes.
    pub max_bytes: usize,
    /// Smallest width and height, pixels.
    pub min_edge: u32,
    /// Largest width and height, pixels.
    pub max_edge: u32,
    /// Whether width must equal height.
    pub square: bool,
}

impl MediaRole {
    /// The specification's limits for this role. A registry may only lower them.
    #[must_use]
    pub const fn limits(self) -> MediaLimits {
        match self {
            Self::Icon => MediaLimits {
                max_bytes: ICON_BYTES_MAX,
                min_edge: ICON_EDGE.0,
                max_edge: ICON_EDGE.1,
                square: true,
            },
            Self::Picture => MediaLimits {
                max_bytes: PICTURE_BYTES_MAX,
                min_edge: 1,
                max_edge: PICTURE_EDGE_MAX,
                square: false,
            },
        }
    }
}

/// Checks the header's dimensions against `limits`.
pub(super) fn check_size(h: &Header, limits: &MediaLimits) -> Result<(), Diagnostic> {
    let edge = limits.min_edge..=limits.max_edge;
    if !edge.contains(&h.width) || !edge.contains(&h.height) {
        return Err(refuse(format!(
            "the picture is {}x{} px; each side must be {}-{} px",
            h.width, h.height, limits.min_edge, limits.max_edge
        )));
    }
    if limits.square && h.width != h.height {
        return Err(refuse(format!(
            "an icon must be square; this is {}x{} px",
            h.width, h.height
        )));
    }
    Ok(())
}
