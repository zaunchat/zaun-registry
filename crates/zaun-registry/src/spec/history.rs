//! `history/<app_id>.json`: every verified release of one bot. The catalog names its
//! `SHA3-256`, so it needs no signature of its own.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::bounded::SpecVersion;
use super::catalog::CatalogBot;
use super::catalog::check::{invalid, release};
use super::delta::PermissionDelta;
use super::ids::{AppId, Version};
use super::key::KeyId;
use super::link::HttpsUrl;
use super::manifest::ReleaseManifest;
use super::release::{Changelog, Channel, YankReason};
use super::trust::Provenance;
use super::value::{Date, GitRev, Sha3Hex, World};
use crate::error::Diagnostic;

/// A history file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct History {
    /// Specification version; `1`.
    pub spec: SpecVersion,
    /// The bot.
    pub app_id: AppId,
    /// Every release, yanked ones included, highest version first.
    pub releases: Vec<CatalogRelease>,
}

/// One verified release: the row, plus what the registry read from the package itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CatalogRelease {
    /// Version (equal to the header's).
    pub version: Version,
    /// Channel the version implies.
    pub channel: Channel,
    /// The day the release row was added.
    pub date: Date,
    /// The registry's immutable copy of the `.zbot` file.
    pub url: HttpsUrl,
    /// `SHA3-256` of the whole file.
    pub sha3: Sha3Hex,
    /// Its size, bytes.
    pub size: u64,
    /// `SHA3-256` of the signed header bytes.
    pub header_hash: Sha3Hex,
    /// The header's `SHA3-256` of the manifest bytes. After download, a client checks that
    /// the package's header holds the same value.
    pub manifest_sha3: Sha3Hex,
    /// The key id of the signing key.
    pub key: KeyId,
    /// The signing key differs from the bot's earlier releases (a maintainer-approved key
    /// transition). Hosts treat this release as a new install, never an update.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub key_changed: bool,
    /// The WIT world (`zaun:bot/bot@<version>`).
    pub world: World,
    /// The header's `created_at`, ms since the epoch.
    pub created_at: u64,
    /// The verified manifest, as read from the package.
    pub manifest: ReleaseManifest,
    /// Compared with an earlier release; none for the first. For display only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<PermissionDelta>,
    /// The source the package was built from.
    pub source: SourceRef,
    /// The verified build attestation, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<Provenance>,
    /// What changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog: Option<Changelog>,
    /// Why it was withdrawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yanked: Option<YankReason>,
}

/// `source` of a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SourceRef {
    /// The repository.
    pub repo: HttpsUrl,
    /// The numeric GitHub repository id, for repositories on `github.com`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo_id: Option<u64>,
    /// The commit.
    pub rev: GitRev,
}

impl History {
    /// Checks the history on its own and against the catalog entry of its bot: same app id,
    /// release count, highest version first, and the catalog's latest releases present with
    /// the same digests and key.
    ///
    /// # Errors
    /// The first problem, as `E-CATALOG-INVALID`.
    pub fn check(&self, bot: &CatalogBot) -> Result<(), Diagnostic> {
        if self.app_id != bot.app_id || self.releases.len() != bot.history.releases as usize {
            return Err(invalid(format!(
                "{}: the history does not match the catalog",
                bot.app_id
            )));
        }
        if self
            .releases
            .windows(2)
            .any(|w| w[0].version.precedence(&w[1].version).is_le())
        {
            return Err(invalid(format!(
                "{}: history versions out of order",
                bot.app_id
            )));
        }
        for r in &self.releases {
            release(&self.app_id, r)?;
        }
        for latest in [&bot.latest.stable, &bot.latest.prerelease]
            .into_iter()
            .flatten()
        {
            let same = self.releases.iter().any(|r| {
                r.version == latest.version
                    && r.sha3 == latest.sha3
                    && r.header_hash == latest.header_hash
                    && r.manifest_sha3 == latest.manifest_sha3
                    && r.key == latest.key
            });
            if !same {
                return Err(invalid(format!(
                    "{} {}: differs from the history",
                    bot.app_id, latest.version
                )));
            }
        }
        Ok(())
    }
}
