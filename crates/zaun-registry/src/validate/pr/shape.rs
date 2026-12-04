//! The change set, computed from both checkouts, and the path allowlist (SEC-6).

use std::collections::{BTreeMap, BTreeSet};

use super::authority::Authority;
use crate::error::{Diagnostic, ErrorCode};
use crate::repo::{PathKind, RepoState, check_path, classify};

/// How a path changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// Only in head.
    Added,
    /// In both, with other bytes (or unreadable in either).
    Modified,
    /// Only in base.
    Deleted,
}

/// Every changed path: the difference of the two checkouts' bytes, plus whatever the event
/// lists (a cross-check; a listed path that is not a valid path is `E-PATH`).
pub(crate) fn changes(
    base: &RepoState,
    head: &RepoState,
    listed: &[String],
    out: &mut Vec<Diagnostic>,
) -> BTreeMap<String, Change> {
    let all: BTreeSet<&String> = [base, head]
        .iter()
        .flat_map(|s| s.files.keys().chain(s.broken.iter()))
        .collect();
    let mut changes = BTreeMap::new();
    for path in all {
        let change = match (base.has(path), head.has(path)) {
            (false, true) => Change::Added,
            (true, false) => Change::Deleted,
            // Equal bytes are no change, even for a file that does not parse on either side;
            // a file that could not be read at all (a link) always counts as changed.
            _ if base.bytes(path).is_some() && base.bytes(path) == head.bytes(path) => continue,
            _ => Change::Modified,
        };
        changes.insert(path.clone(), change);
    }
    for path in listed {
        match check_path(path) {
            Err(d) => out.push(d),
            Ok(()) => {
                let change = if head.has(path) {
                    Change::Modified
                } else {
                    Change::Deleted
                };
                changes.entry(path.clone()).or_insert(change);
            }
        }
    }
    changes
}

/// The bots (by app id) and publisher handles a change touches.
pub(crate) fn touched(changes: &BTreeMap<String, Change>) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut bots, mut publishers) = (BTreeSet::new(), BTreeSet::new());
    for path in changes.keys() {
        match classify(path) {
            PathKind::Bot { app_id, .. } => {
                bots.insert(app_id.to_owned());
            }
            PathKind::Publisher(name) => {
                publishers.insert(name.strip_suffix(".toml").unwrap_or(name).to_owned());
            }
            _ => {}
        }
    }
    (bots, publishers)
}

fn listing_publisher(state: &RepoState, app_id: &str) -> Option<String> {
    let listing = state.bots.get(app_id)?.listing.as_ref()?;
    Some(listing.publisher.to_string())
}

/// Refuses, for an author who is not a registry maintainer, deletions and maintainer-only
/// paths (`E-PROTECTED-PATH`), and more than one bot, a publisher file other than that
/// bot's, or a path outside the layout (`E-PR-SHAPE`).
pub(crate) fn check(
    changes: &BTreeMap<String, Change>,
    base: &RepoState,
    head: &RepoState,
    auth: &Authority,
    out: &mut Vec<Diagnostic>,
) {
    if auth.maintainer {
        return;
    }
    let shape = |m: String, p: &str| Diagnostic::error(ErrorCode::PrShape, m).in_file(p);
    let protect = |m: String, p: &str| Diagnostic::error(ErrorCode::ProtectedPath, m).in_file(p);
    for (path, change) in changes {
        let kind = classify(path);
        // Repository configuration (`.github/`, `.gitattributes`, ...) is maintainer-only;
        // any other path outside the data directories is simply not on the allowlist.
        let config = path.starts_with('.');
        match kind {
            _ if *change == Change::Deleted => out.push(protect(
                format!("{path} is deleted; only registry maintainers delete"),
                path,
            )),
            PathKind::Bot { .. } | PathKind::Publisher(_) => {}
            PathKind::Stray | PathKind::Other if !config => out.push(shape(
                format!("{path} is outside the files a change may touch"),
                path,
            )),
            _ => out.push(protect(format!("{path} is maintainer-only"), path)),
        }
    }
    let (bots, publishers) = touched(changes);
    if bots.len() > 1 {
        let list = bots.iter().cloned().collect::<Vec<_>>().join(", ");
        out.push(Diagnostic::error(
            ErrorCode::PrShape,
            format!("the change touches {} bots: {list}", bots.len()),
        ));
        return;
    }
    let allowed: BTreeSet<String> = bots
        .iter()
        .flat_map(|b| [listing_publisher(base, b), listing_publisher(head, b)])
        .flatten()
        .collect();
    for handle in &publishers {
        let ok = if bots.is_empty() {
            publishers.len() == 1
        } else {
            allowed.contains(handle)
        };
        if !ok {
            let path = format!("publishers/{handle}.toml");
            let msg = format!("{path} is not the publisher file of the bot this change touches");
            out.push(shape(msg, &path));
        }
    }
}
