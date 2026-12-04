//! Reading `releases.toml`, with a clear finding for a repeated version.

use std::collections::BTreeSet;

use crate::error::{Diagnostic, ErrorCode};
use crate::spec::{Format, ReleasesFile, read};

/// Reads `releases.toml`; a version listed twice is `E-VERSION-ORDER`, not a bare parse error.
pub(super) fn releases(path: &str, bytes: &[u8]) -> Result<ReleasesFile, Diagnostic> {
    read::<ReleasesFile>(path, bytes).map_err(|d| {
        if d.code != ErrorCode::Parse || bytes.len() > ReleasesFile::MAX_BYTES {
            return d;
        }
        let value = std::str::from_utf8(bytes)
            .ok()
            .and_then(|t| t.parse::<toml::Table>().ok());
        let rows = value
            .as_ref()
            .and_then(|t| t.get("release"))
            .and_then(toml::Value::as_array);
        let mut seen = BTreeSet::new();
        let repeated = rows
            .into_iter()
            .flatten()
            .filter_map(|r| r.get("version").and_then(toml::Value::as_str))
            .find(|v| !seen.insert(*v));
        match repeated {
            Some(v) => Diagnostic::error(
                ErrorCode::VersionOrder,
                format!("version {v} is listed twice"),
            )
            .in_file(path)
            .with_hint("Every release needs a new, higher version; never repeat one."),
            None => d,
        }
    })
}
