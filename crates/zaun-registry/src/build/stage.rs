//! [`stage`]: the packages a publish run must re-host. For every release row that the last
//! published catalog does not hold, the publisher's file is fetched from the row's `url`
//! under the registry's download rules and verified again, as the first step of re-hosting
//! (spec section 17). Nothing here uploads anything.

use std::collections::BTreeSet;

use zaun_community_protocol::crypto::content_hash;

use super::Published;
use super::bots::delisted;
use super::dropped::{LeftOut, left_out, unaccepted};
use super::io::StageOutput;
use super::publishers::revoked_keys;
use super::releases::{BotBuild, key_accepted};
use crate::error::{Diagnostic, ErrorCode};
use crate::fetch::{Fetch, FetchPolicy};
use crate::package::{PackageLimits, VerifiedPackage, inspect};
use crate::repo::RepoState;
use crate::spec::{AppId, KeyId, Policy, ReleaseRow, Sha3Hex};
use crate::validate::package_mismatches;

/// One release to re-host: its row, the publisher's file and what verification found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    /// The bot.
    pub app_id: AppId,
    /// The merged release row.
    pub row: ReleaseRow,
    /// The exact bytes fetched from the row's `url`.
    pub bytes: Vec<u8>,
    /// The verified package, matching the row.
    pub package: VerifiedPackage,
}

impl Staged {
    /// The registry's release tag: `<app_id>@<version>`.
    #[must_use]
    pub fn tag(&self) -> String {
        format!("{}@{}", self.app_id, self.row.version)
    }

    /// The registry's asset name: `<app_id>-<version>.zbot`.
    #[must_use]
    pub fn asset(&self) -> String {
        format!("{}-{}.zbot", self.app_id, self.row.version)
    }
}

/// Fetches and verifies every release row of `repo` that `previous` has not published,
/// in app id and row order. Bots that an advisory delists, and bots whose listing,
/// releases or publisher file did not parse, are skipped (validation reports those). A row
/// that fails is left out with a warning, so one publisher's broken upload or revoked key
/// does not hold up every other release or the weekly re-sign.
#[must_use]
pub fn stage(repo: &RepoState, previous: Option<&Published>, fetch: &dyn Fetch) -> StageOutput {
    let mut done = StageOutput::default();
    let (staged, out) = (&mut done.staged, &mut done.diagnostics);
    let Some(registry) = &repo.registry else {
        let msg = "the registry has no valid registry.toml";
        out.push(Diagnostic::error(ErrorCode::Parse, msg).in_file("registry.toml"));
        return done;
    };
    let delisted = delisted(repo);
    let revoked: BTreeSet<KeyId> = revoked_keys(repo, &mut Vec::new())
        .iter()
        .map(|k| k.id)
        .collect();
    for dir in repo.bots.values() {
        if delisted.contains(dir.app_id.as_str()) {
            continue;
        }
        let (Some(listing), Some(rows)) = (&dir.listing, &dir.releases) else {
            continue;
        };
        let history = previous.and_then(|p| p.histories.get(dir.app_id.as_str()));
        let bot = BotBuild {
            app_id: &dir.app_id,
            listing,
            rows: &rows.releases,
            previous: history,
            publisher: repo.publishers.get(listing.publisher.as_str()),
        };
        let file = dir.path("releases.toml");
        let mut accepted: BTreeSet<KeyId> = BTreeSet::new();
        for row in bot.rows {
            let published =
                history.is_some_and(|h| h.releases.iter().any(|r| r.version == row.version));
            if !published && !key_accepted(&bot, row, &accepted, &revoked) {
                out.push(left_out(false, unaccepted(row).in_file(&file)));
                done.left_out.push(LeftOut::new(&dir.app_id, row));
                continue;
            }
            accepted.insert(row.key);
            if published {
                continue;
            }
            match fetch_row(fetch, &registry.policy, &dir.app_id, row) {
                Ok((bytes, package)) => staged.push(Staged {
                    app_id: dir.app_id.clone(),
                    row: row.clone(),
                    bytes,
                    package,
                }),
                Err(found) => {
                    out.extend(found.into_iter().map(|d| left_out(false, d.in_file(&file))));
                    done.left_out.push(LeftOut::new(&dir.app_id, row));
                }
            }
        }
    }
    done
}

/// The publisher's file of `row`: fetched, matched with the row's size and digest before it
/// is parsed, inspected, then matched with the rest of the row.
fn fetch_row(
    fetch: &dyn Fetch,
    policy: &Policy,
    app_id: &AppId,
    row: &ReleaseRow,
) -> Result<(Vec<u8>, VerifiedPackage), Vec<Diagnostic>> {
    let v = &row.version;
    let body = fetch
        .get(row.url.as_str(), &FetchPolicy::package(policy))
        .map_err(|d| {
            vec![Diagnostic {
                message: format!("{v}: {}", d.message),
                ..d
            }]
        })?;
    let sha3 = Sha3Hex::from_bytes(&content_hash(&body.bytes));
    let size = u64::try_from(body.bytes.len()).unwrap_or(u64::MAX);
    if size != row.size || sha3 != row.sha3 {
        let msg = format!(
            "{v}: the file at its url is {size} bytes with SHA3 {sha3}; the merged row says {} bytes, {}",
            row.size, row.sha3
        );
        return Err(vec![Diagnostic::error(ErrorCode::Digest, msg).with_hint(
            "The publisher's file changed after review; nothing is re-hosted until the row and the file agree.",
        )]);
    }
    let package = inspect(&body.bytes, &PackageLimits::from(policy)).map_err(|d| {
        vec![Diagnostic {
            message: format!("{v}: {}", d.message),
            ..d
        }]
    })?;
    let wrong = package_mismatches(app_id, row, &package);
    if !wrong.is_empty() {
        return Err(wrong);
    }
    Ok((body.bytes, package))
}
