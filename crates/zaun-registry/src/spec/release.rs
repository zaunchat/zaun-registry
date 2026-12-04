//! `bots/<app_id>/releases.toml`: one append-only row per published version.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::ids::Version;
use super::key::KeyId;
use super::limits::{CHANGELOG_MAX, RELEASES_MAX, YANK_REASON};
use super::link::HttpsUrl;
use super::list::{Distinct, Set};
use super::text::{Markdown, Text};
use super::value::{Date, GitRev, Sha3Hex};

/// A changelog: restricted Markdown, at most 4000 characters.
pub type Changelog = Markdown<1, CHANGELOG_MAX>;
/// Why a release was yanked: one line, 1–200 characters.
pub type YankReason = Text<{ YANK_REASON.0 }, { YANK_REASON.1 }>;

/// A release channel. It is never chosen: a version with a pre-release part
/// (`1.2.0-beta.1`) is `prerelease`, any other is `stable`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    /// No pre-release part.
    Stable,
    /// A pre-release part.
    Prerelease,
}

/// A releases file: `[[release]]` rows, oldest first. `zbot submit` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReleasesFile {
    /// The rows, in the order they were added. No version appears twice.
    #[serde(default, rename = "release", skip_serializing_if = "Set::is_empty")]
    pub releases: Set<ReleaseRow, 0, RELEASES_MAX>,
}

/// One release. Once merged, only `yanked` may change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReleaseRow {
    /// The package version (equal to the signed header's).
    pub version: Version,
    /// Equal to the channel the version implies.
    pub channel: Channel,
    /// Where the publisher uploaded the `.zbot` file.
    pub url: HttpsUrl,
    /// `SHA3-256` of the whole `.zbot` file.
    pub sha3: Sha3Hex,
    /// `SHA3-256` of the signed header bytes: the package's identity.
    pub header_hash: Sha3Hex,
    /// Size of the `.zbot` file, bytes.
    pub size: u64,
    /// The key id of the key that signed the package (equal to the header's). Once merged, the
    /// key is proven: its holder signed a release the registry verified.
    pub key: KeyId,
    /// The source commit the package was built from.
    pub source_rev: GitRev,
    /// The numeric GitHub repository id of the listing's `source.repo` at release time.
    /// Required when `source.repo` is on `github.com`; registry CI checks it through the API.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo_id: Option<u64>,
    /// The day the row was added.
    pub date: Date,
    /// What changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog: Option<Changelog>,
    /// Why the release was withdrawn. A yanked release stays in the history but is never
    /// offered as an install or update.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yanked: Option<YankReason>,
}

impl Distinct for ReleaseRow {
    fn distinct_keys(&self) -> Vec<String> {
        vec![self.version.to_string()]
    }
}
