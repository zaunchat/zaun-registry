//! Path rules: what a repository path may look like, which file of the layout it is, how
//! large it may be, and which paths collide.

use crate::error::{Diagnostic, ErrorCode};
use crate::spec::limits::{PICTURE_BYTES_MAX, PREVIEW_BYTES_MAX, README_BYTES_MAX, TOML_BYTES_MAX};
use crate::spec::{MediaPath, PreviewPath};

/// The largest file outside the registry's data directories read, bytes.
pub(crate) const OTHER_BYTES_MAX: usize = 4 << 20;

/// The first bytes of a Git LFS pointer file.
const LFS_POINTER: &[u8] = b"version https://git-lfs.github.com/spec/";

/// Which file of the registry layout a path is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind<'a> {
    /// `registry.toml`.
    Registry,
    /// `publishers/<stem>`, with the file name after `publishers/`.
    Publisher(&'a str),
    /// A file under `bots/<app_id>/`.
    Bot {
        /// The directory name.
        app_id: &'a str,
        /// The path inside the bot's directory.
        rel: &'a str,
    },
    /// `advisories/<name>`.
    Advisory(&'a str),
    /// `collections/<name>`.
    Collection(&'a str),
    /// Anything under a data directory that is not one of the shapes above (`bots/x` as a
    /// file, or a nested publisher file).
    Stray,
    /// Anything outside the data directories (`.github/`, the root README, ...).
    Other,
}

/// Classifies a repository-relative path.
#[must_use]
pub fn classify(path: &str) -> PathKind<'_> {
    let Some((top, rest)) = path.split_once('/') else {
        return if path == "registry.toml" {
            PathKind::Registry
        } else {
            PathKind::Other
        };
    };
    let nested = rest.contains('/');
    match top {
        "publishers" | "advisories" | "collections" if nested => PathKind::Stray,
        "publishers" => PathKind::Publisher(rest),
        "advisories" => PathKind::Advisory(rest),
        "collections" => PathKind::Collection(rest),
        "bots" => match rest.split_once('/') {
            Some((app_id, rel)) if !rel.is_empty() => PathKind::Bot { app_id, rel },
            _ => PathKind::Stray,
        },
        _ => PathKind::Other,
    }
}

/// Whether `rel` is a file a bot directory may hold: `listing.toml`, `releases.toml`,
/// `README.md`, a picture path or a preview path.
#[must_use]
pub fn bot_file_allowed(rel: &str) -> bool {
    matches!(rel, "listing.toml" | "releases.toml" | "README.md")
        || rel.parse::<MediaPath>().is_ok()
        || rel.parse::<PreviewPath>().is_ok()
}

/// Refuses a path that is empty, absolute, not printable ASCII, holds a backslash, an empty
/// segment, `.` or `..`.
///
/// # Errors
/// `E-PATH`, naming the path.
pub fn check_path(path: &str) -> Result<(), Diagnostic> {
    let bad = |why: &str| {
        Err(Diagnostic::error(ErrorCode::Path, format!("the path {path:?} {why}")).in_file(path))
    };
    if !path.bytes().all(|b| (0x21..=0x7e).contains(&b)) {
        return bad("is not printable ASCII without spaces");
    }
    if path.is_empty() || path.starts_with('/') || path.contains('\\') {
        return bad("is not a relative path with / separators");
    }
    if path
        .split('/')
        .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return bad("has an empty, `.` or `..` segment");
    }
    Ok(())
}

/// The largest size the file at `path` may have, and the code for a larger one.
pub(crate) fn size_cap(path: &str) -> (usize, ErrorCode) {
    match classify(path) {
        PathKind::Registry
        | PathKind::Publisher(_)
        | PathKind::Advisory(_)
        | PathKind::Collection(_) => (TOML_BYTES_MAX, ErrorCode::Limit),
        PathKind::Bot {
            rel: "README.md", ..
        } => (README_BYTES_MAX, ErrorCode::Readme),
        PathKind::Bot { rel, .. } if rel.ends_with(".toml") => (TOML_BYTES_MAX, ErrorCode::Limit),
        PathKind::Bot { rel, .. } if rel.ends_with(".json") => {
            (PREVIEW_BYTES_MAX, ErrorCode::Limit)
        }
        PathKind::Bot { .. } => (PICTURE_BYTES_MAX, ErrorCode::Limit),
        PathKind::Stray | PathKind::Other => (OTHER_BYTES_MAX, ErrorCode::Limit),
    }
}

/// `E-PATH` when `bytes` is a Git LFS pointer rather than the file itself.
pub(crate) fn check_not_lfs(path: &str, bytes: &[u8]) -> Result<(), Diagnostic> {
    if bytes.starts_with(LFS_POINTER) {
        return Err(Diagnostic::error(
            ErrorCode::Path,
            "the file is a Git LFS pointer, not the file itself",
        )
        .in_file(path));
    }
    Ok(())
}
