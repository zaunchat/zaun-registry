//! A bot's verified releases: each row's package from the registry's own copy, matched with
//! the row, then the delta from the release before it and the latest of each channel.

use std::collections::BTreeSet;

use super::dropped::{left_out, unaccepted};
use super::source::{PackageSource, asset_url};
use crate::delta::permission_delta;
use crate::error::{Diagnostic, ErrorCode};
use crate::spec::{
    AppId, CatalogRelease, History, HttpsUrl, KeyId, KeyStatus, Listing, Publisher, ReleaseRow,
    SourceRef, World,
};
use crate::validate::package_mismatches;

/// One bot's inputs.
pub(super) struct BotBuild<'a> {
    pub(super) app_id: &'a AppId,
    pub(super) listing: &'a Listing,
    pub(super) rows: &'a [ReleaseRow],
    /// The bot's history as last published, for the source repo at release time.
    pub(super) previous: Option<&'a History>,
    /// The file of the publisher the listing names, when it parsed.
    pub(super) publisher: Option<&'a Publisher>,
}

/// Whether `row` is signed by a key the registry accepts for this bot: a key its
/// publisher's file lists and does not revoke, or the key of an earlier row of the bot that
/// was published or accepted (a bot keeps its key across a transfer), and in either case a
/// key that no publisher file or advisory revokes. PR validation checks the rest; this
/// catches a row that reached the branch without it, or whose key was revoked since
/// (SEC-2).
pub(super) fn key_accepted(
    bot: &BotBuild<'_>,
    row: &ReleaseRow,
    accepted: &BTreeSet<KeyId>,
    revoked: &BTreeSet<KeyId>,
) -> bool {
    !revoked.contains(&row.key)
        && (accepted.contains(&row.key)
            || bot.publisher.is_some_and(|p| {
                p.keys
                    .iter()
                    .any(|k| k.id == row.key && k.status != KeyStatus::Revoked)
            }))
}

/// The releases of `bot` whose package verified and matched its row, highest version first.
/// A release that fails is left out with a finding in `out`: an error when it was
/// published, a warning when it never was ([`super::dropped::left_out`]).
pub(super) fn verified(
    source: &dyn PackageSource,
    asset_base: &HttpsUrl,
    bot: &BotBuild<'_>,
    revoked: &BTreeSet<KeyId>,
    out: &mut Vec<Diagnostic>,
) -> Vec<CatalogRelease> {
    let file = format!("bots/{}/releases.toml", bot.app_id);
    let mut done: Vec<CatalogRelease> = Vec::new();
    let mut prev_key: Option<KeyId> = None;
    let mut accepted: BTreeSet<KeyId> = BTreeSet::new();
    for row in bot.rows {
        let published = bot
            .previous
            .is_some_and(|h| h.releases.iter().any(|r| r.version == row.version));
        if !published && !key_accepted(bot, row, &accepted, revoked) {
            out.push(left_out(false, unaccepted(row).in_file(&file)));
            continue;
        }
        accepted.insert(row.key);
        // A row refused for its key never counts as the previous key.
        let key_changed = prev_key.is_some_and(|k| k != row.key);
        prev_key = Some(row.key);
        let checked = asset_url(asset_base, bot.app_id, row).and_then(|url| {
            let pkg = source.package(bot.app_id, row, &url)?;
            Ok((url, pkg))
        });
        let (url, pkg) = match checked {
            Ok(found) => found,
            Err(d) => {
                out.push(left_out(published, d.in_file(&file)));
                continue;
            }
        };
        let wrong = package_mismatches(bot.app_id, row, &pkg);
        if !wrong.is_empty() {
            out.extend(
                wrong
                    .into_iter()
                    .map(|d| left_out(published, d.in_file(&file))),
            );
            continue;
        }
        let world = match pkg.header.world.parse::<World>() {
            Ok(world) => world,
            Err(e) => {
                let d = Diagnostic::error(ErrorCode::World, format!("{}: {e}", row.version));
                out.push(left_out(published, d.in_file(&file)));
                continue;
            }
        };
        let repo = bot
            .previous
            .and_then(|h| h.releases.iter().find(|r| r.version == row.version))
            .map_or_else(
                || bot.listing.source.repo.clone(),
                |r| r.source.repo.clone(),
            );
        done.push(CatalogRelease {
            version: row.version.clone(),
            channel: row.channel,
            date: row.date.clone(),
            url,
            sha3: pkg.sha3,
            size: pkg.size,
            header_hash: pkg.header_hash,
            manifest_sha3: pkg.manifest_sha3,
            key: pkg.key,
            key_changed,
            world,
            created_at: pkg.header.created_at,
            manifest: pkg.manifest,
            delta: None,
            source: SourceRef {
                repo,
                repo_id: row.repo_id,
                rev: row.source_rev.clone(),
            },
            provenance: None,
            changelog: row.changelog.clone(),
            yanked: row.yanked.clone(),
        });
    }
    done.sort_by(|a, b| a.version.precedence(&b.version));
    for i in 0..done.len() {
        // A release signed by a revoked key counts as yanked (spec section 13).
        let from = done[..i]
            .iter()
            .rev()
            .find(|r| r.yanked.is_none() && !revoked.contains(&r.key));
        let delta = from.map(|f| {
            permission_delta(
                &f.version,
                f.manifest.manifest(),
                done[i].manifest.manifest(),
            )
        });
        if let Some(r) = done.get_mut(i) {
            r.delta = delta;
        }
    }
    done.reverse();
    done
}
