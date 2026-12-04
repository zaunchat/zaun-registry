//! What was published before: the next serial, and the rule that no published release row
//! disappears or changes except to become yanked (SEC-17).

use std::collections::{BTreeMap, BTreeSet};

use super::source::asset_url;
use crate::error::{Diagnostic, ErrorCode};
use crate::repo::RepoState;
use crate::spec::limits::CLOCK_SKEW_SECS;
use crate::spec::{Catalog, CatalogBot, CatalogRelease, History, HttpsUrl, ReleaseRow};

/// The catalog last published and the history file of each of its bots. The caller
/// verifies the catalog with the registry key and each history against its hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    /// The live catalog.
    pub catalog: Catalog,
    /// `history/<app_id>.json` of each bot in it, by app id.
    pub histories: BTreeMap<String, History>,
}

/// `max(previous + 1, now)`, refused when it would be more than a day ahead of `now`.
///
/// # Errors
/// `E-CATALOG-FUTURE`.
pub fn next_serial(previous: Option<u64>, now: u64) -> Result<u64, Diagnostic> {
    let serial = previous.map_or(now, |p| p.saturating_add(1).max(now));
    if serial > now.saturating_add(CLOCK_SKEW_SECS) {
        return Err(Diagnostic::error(
            ErrorCode::CatalogFuture,
            format!("the next serial {serial} is more than a day ahead of now ({now}); clients would refuse it"),
        )
        .with_hint("Check this machine's clock; never publish a serial from the future."));
    }
    Ok(serial)
}

fn same(r: &CatalogRelease, row: &ReleaseRow) -> bool {
    r.sha3 == row.sha3
        && r.header_hash == row.header_hash
        && r.size == row.size
        && r.key == row.key
        && r.date == row.date
        && r.channel == row.channel
        && r.source.rev == row.source_rev
        && r.source.repo_id == row.repo_id
        && r.changelog == row.changelog
}

/// An error when this build would name `published`'s copy at another URL than the catalog
/// did: clients and pinned installs know a release by that URL, and the old copy may be gone.
fn moved(
    asset_base: &HttpsUrl,
    bot: &CatalogBot,
    published: &CatalogRelease,
    row: &ReleaseRow,
) -> Option<Diagnostic> {
    let url = asset_url(asset_base, &bot.app_id, row).ok()?;
    if url == published.url {
        return None;
    }
    let msg = format!(
        "release {} was published at {} and this build would move it to {url}",
        row.version, published.url
    );
    let v = &row.version;
    let old_base = published
        .url
        .as_str()
        .strip_suffix(&format!("/{}%40{v}/{}-{v}.zbot", bot.app_id, bot.app_id))
        .unwrap_or("the base the published catalog used");
    let hint = format!(
        "Build with --asset-base {old_base}. A published release keeps its URL, even when the registry moves."
    );
    Some(Diagnostic::error(ErrorCode::AppendOnly, msg).with_hint(hint))
}

/// Errors for every published release whose row is gone or changed (other than a newly
/// set `yanked`) or whose copy this build would name at another `url`, for a published bot
/// whose history was not given, and for a published bot directory that is gone without an
/// advisory delisting it.
pub(super) fn compare(
    state: &RepoState,
    previous: &Published,
    asset_base: &HttpsUrl,
    delisted: &BTreeSet<&str>,
    out: &mut Vec<Diagnostic>,
) {
    for bot in &previous.catalog.bots {
        let id = bot.app_id.as_str();
        let file = format!("bots/{id}/releases.toml");
        let Some(history) = previous.histories.get(id) else {
            let msg = format!(
                "the published history of {id} was not given, so its rows cannot be compared"
            );
            out.push(Diagnostic::error(ErrorCode::Fetch, msg));
            continue;
        };
        if let Err(d) = history.check(bot) {
            out.push(d);
            continue;
        }
        let Some(dir) = state.bots.get(id) else {
            // A delisted bot may go; any other published bot keeps its directory, so its
            // history stays (SEC-17).
            let msg = format!("{id} was published and its directory is gone");
            let d = if delisted.contains(id) {
                Diagnostic::warning(
                    ErrorCode::ProtectedPath,
                    format!("{msg}; it is delisted and leaves the catalog"),
                )
            } else {
                Diagnostic::error(ErrorCode::AppendOnly, msg).with_hint(
                    "Restore the directory. To remove a published bot, delist it with an advisory.",
                )
            };
            out.push(d.in_file(format!("bots/{id}")));
            continue;
        };
        let rows = dir
            .releases
            .as_ref()
            .map(|r| r.releases.to_vec())
            .unwrap_or_default();
        for r in &history.releases {
            let msg = match rows.iter().find(|row| row.version == r.version) {
                None => format!("release {} was published and its row is gone", r.version),
                Some(row) if !same(r, row) => {
                    format!("release {} differs from the published release", r.version)
                }
                Some(row) if r.yanked.is_some() && row.yanked != r.yanked => {
                    format!(
                        "release {} was published yanked; a yank is never changed or cleared",
                        r.version
                    )
                }
                Some(row) => {
                    if let Some(d) = moved(asset_base, bot, r, row) {
                        out.push(d.in_file(&file));
                    }
                    continue;
                }
            };
            out.push(Diagnostic::error(ErrorCode::AppendOnly, msg).in_file(&file));
        }
    }
}
