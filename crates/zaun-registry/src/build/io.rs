//! What [`super::build`] reads and writes.

use std::collections::BTreeMap;

use super::{PackageSource, Published};
use crate::error::Diagnostic;
use crate::fetch::Fetch;
use crate::repo::RepoState;
use crate::spec::{Catalog, HttpsUrl};

/// What [`build`] reads.
pub struct BuildInput<'a> {
    /// The validated default branch.
    pub repo: &'a RepoState,
    /// Where each release's re-hosted package comes from.
    pub packages: &'a dyn PackageSource,
    /// The base of the registry's own release asset URLs, like
    /// `https://github.com/zaunchat/community-bots/releases/download`.
    pub asset_base: &'a HttpsUrl,
    /// Now, Unix seconds: `issued_at`, and the floor of `serial`.
    pub now: u64,
    /// What was published before, if anything (its serial, and the append-only check).
    pub previous: Option<&'a Published>,
    /// Fetches domain namespace proofs again; `None` leaves domain namespaces unverified.
    pub fetch: Option<&'a dyn Fetch>,
}

impl std::fmt::Debug for BuildInput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BuildInput")
            .field("now", &self.now)
            .finish_non_exhaustive()
    }
}

/// Everything a registry publishes next to `catalog.json.sig`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildOutput {
    /// The catalog.
    pub catalog: Catalog,
    /// Its exact bytes, which the registry key signs.
    pub catalog_json: Vec<u8>,
    /// `history/<app_id>.json` path to bytes.
    pub histories: BTreeMap<String, Vec<u8>>,
    /// `bots/<app_id>/<file>` path to bytes: READMEs, pictures and previews.
    pub files: BTreeMap<String, Vec<u8>>,
    /// Warnings, and errors for releases left out.
    pub diagnostics: Vec<Diagnostic>,
}
