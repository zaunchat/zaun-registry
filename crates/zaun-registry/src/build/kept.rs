//! What the new catalog must keep: every release a previous catalog published (SEC-17), and
//! only listed bots in collections.

use std::collections::{BTreeMap, BTreeSet};

use super::previous::Published;
use crate::error::{Diagnostic, ErrorCode};
use crate::repo::RepoState;
use crate::spec::CatalogCollection;

/// Errors for every published release of a bot that is still listed (not delisted by an
/// advisory) and is missing from this build, whatever the cause (a fetch failure, a broken
/// file). A published release never disappears from the signed history.
pub(super) fn published_kept(
    previous: &Published,
    built: &BTreeMap<String, BTreeSet<String>>,
    delisted: &BTreeSet<&str>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for bot in &previous.catalog.bots {
        let id = bot.app_id.as_str();
        let Some(history) = previous.histories.get(id) else {
            continue;
        };
        if delisted.contains(id) {
            continue;
        }
        let now = built.get(id);
        for r in &history.releases {
            if now.is_some_and(|v| v.contains(r.version.as_str())) {
                continue;
            }
            let msg = format!(
                "release {} of {id} was published and is missing from this build",
                r.version
            );
            out.push(
                Diagnostic::error(ErrorCode::AppendOnly, msg)
                    .in_file(format!("bots/{id}/releases.toml"))
                    .with_hint(
                        "Fix the cause reported for this release (often the registry's copy could not be fetched) and build again; to remove a bot, delist it with an advisory.",
                    ),
            );
        }
    }
    out
}

/// The collections, each naming only bots this catalog lists. An unlisted bot is left out
/// with a warning, and a collection left empty is dropped.
pub(super) fn collections(
    repo: &RepoState,
    listed: &BTreeSet<&str>,
    out: &mut Vec<Diagnostic>,
) -> Vec<CatalogCollection> {
    let mut result = Vec::new();
    for (slug, c) in &repo.collections {
        let file = format!("collections/{slug}.toml");
        let mut kept = Vec::new();
        for app_id in &c.bots {
            if listed.contains(app_id.as_str()) {
                kept.push(app_id.clone());
            } else {
                let msg =
                    format!("{app_id} is not listed in this catalog; it is left out of {slug}");
                out.push(Diagnostic::warning(ErrorCode::Parse, msg).in_file(&file));
            }
        }
        let (Ok(bots), Ok(slug)) = (kept.try_into(), slug.parse()) else {
            continue;
        };
        let mut collection = c.clone();
        collection.bots = bots;
        result.push(CatalogCollection { slug, collection });
    }
    result
}
