//! The catalog's bots: for each bot directory that no advisory delists, its verified
//! releases, its history file, and the files of its listing.

use std::collections::{BTreeMap, BTreeSet};

use super::dropped::{LeftOut, never_published};
use super::output::{canonical_json, sha3};
use super::{BuildInput, releases};
use crate::error::{Diagnostic, ErrorCode};
use crate::repo::RepoState;
use crate::spec::{BotFile, CatalogBot, FileRef, History, HistoryRef, KeyId, SpecVersion};
use crate::validate::published_files;

/// What [`bots`] makes.
#[derive(Debug, Default)]
pub(super) struct Built {
    pub(super) bots: Vec<CatalogBot>,
    pub(super) histories: BTreeMap<String, Vec<u8>>,
    pub(super) files: BTreeMap<String, Vec<u8>>,
    /// The versions built for each bot, by app id.
    pub(super) versions: BTreeMap<String, BTreeSet<String>>,
    /// Rows never published that were left out with a warning.
    pub(super) left_out: Vec<LeftOut>,
}

/// The app ids an advisory that is not withdrawn delists.
pub(super) fn delisted(repo: &RepoState) -> BTreeSet<&str> {
    repo.advisories
        .values()
        .filter(|a| a.withdrawn.is_none())
        .flat_map(|a| {
            a.affected
                .iter()
                .filter(|e| e.delisted)
                .map(|e| e.app_id.as_str())
        })
        .collect()
}

/// Every listed bot, ordered by app id: one with at least one verified release and no
/// advisory (not withdrawn) that delists it.
pub(super) fn bots(
    input: &BuildInput<'_>,
    revoked: &BTreeSet<KeyId>,
    out: &mut Vec<Diagnostic>,
) -> Result<Built, Diagnostic> {
    let repo = input.repo;
    let delisted = delisted(repo);
    let mut built = Built::default();
    for dir in repo
        .bots
        .values()
        .filter(|b| !delisted.contains(b.app_id.as_str()))
    {
        let (Some(listing), Some(rows)) = (&dir.listing, &dir.releases) else {
            continue;
        };
        let handle = listing.publisher.as_str();
        let Some(publisher) = repo.publishers.get(handle) else {
            let msg = format!(
                "{} names publisher {handle}, whose file is missing or does not parse; the bot is left out",
                dir.app_id
            );
            out.push(Diagnostic::error(ErrorCode::Parse, msg).in_file(dir.path("listing.toml")));
            continue;
        };
        let history = input
            .previous
            .and_then(|p| p.histories.get(dir.app_id.as_str()));
        let bot = releases::BotBuild {
            app_id: &dir.app_id,
            listing,
            rows: &rows.releases,
            previous: history,
            publisher: Some(publisher),
        };
        let verified = releases::verified(input.packages, input.asset_base, &bot, revoked, out);
        built.left_out.extend(never_published(&bot, &verified));
        built.versions.insert(
            dir.app_id.to_string(),
            verified.iter().map(|r| r.version.to_string()).collect(),
        );
        if verified.is_empty() {
            continue;
        }
        let latest = super::latest::latest(&verified, revoked);
        let count = u32::try_from(verified.len()).unwrap_or(u32::MAX);
        let history = History {
            spec: SpecVersion,
            app_id: dir.app_id.clone(),
            releases: verified,
        };
        let bytes = canonical_json(&history)?;
        let mut refs = Vec::new();
        for rel in published_files(dir, listing) {
            let path = dir.path(&rel);
            let (Some(data), Ok(file)) = (repo.files.get(&path), rel.parse::<BotFile>()) else {
                continue;
            };
            refs.push(FileRef {
                path: file,
                sha3: sha3(data),
                size: data.len() as u64,
            });
            built.files.insert(path, data.clone());
        }
        built.bots.push(CatalogBot {
            app_id: dir.app_id.clone(),
            listing: listing.clone(),
            files: refs,
            latest,
            history: HistoryRef {
                sha3: sha3(&bytes),
                releases: count,
            },
        });
        built.histories.insert(HistoryRef::path(&dir.app_id), bytes);
    }
    Ok(built)
}
