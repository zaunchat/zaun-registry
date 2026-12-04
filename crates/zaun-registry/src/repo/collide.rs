//! Paths that differ only in case collide on case-insensitive file systems (SEC-7).

use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Diagnostic, ErrorCode};

/// `E-PATH` for every path (or directory prefix) that equals another when lower-cased.
pub(super) fn collisions<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<Diagnostic> {
    let mut by_lower: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for path in paths {
        let mut end = 0;
        for segment in path.split('/') {
            end += segment.len();
            let prefix = path.get(..end).unwrap_or(path);
            by_lower
                .entry(prefix.to_ascii_lowercase())
                .or_default()
                .insert(prefix);
            end += 1;
        }
    }
    by_lower
        .values()
        .filter(|same| same.len() > 1)
        .flat_map(|same| {
            let all = same.iter().copied().collect::<Vec<_>>().join(", ");
            same.iter().map(move |p| {
                Diagnostic::error(
                    ErrorCode::Path,
                    format!("these paths differ only in case: {all}"),
                )
                .in_file(*p)
            })
        })
        .collect()
}
