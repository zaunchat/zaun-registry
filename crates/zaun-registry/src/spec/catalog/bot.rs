//! A catalog's bot and publisher entries.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::spec::history::CatalogRelease;
use crate::spec::ids::{AppId, Namespace};
use crate::spec::key::KeyId;
use crate::spec::listing::Listing;
use crate::spec::names::Handle;
use crate::spec::path::BotFile;
use crate::spec::publisher::Publisher;
use crate::spec::value::Sha3Hex;

/// One bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CatalogBot {
    /// The bot.
    pub app_id: AppId,
    /// Its listing, as merged.
    pub listing: Listing,
    /// The listing's files published next to the catalog under `bots/<app_id>/`.
    pub files: Vec<FileRef>,
    /// The newest release of each channel that is not yanked.
    pub latest: Latest,
    /// Every release, in `history/<app_id>.json`.
    pub history: HistoryRef,
}

/// `latest` of a bot.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct Latest {
    /// The newest stable release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stable: Option<CatalogRelease>,
    /// The newest pre-release, only when it is newer than `stable`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prerelease: Option<CatalogRelease>,
}

/// A file of a listing (README, icon, screenshot, preview) and its digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FileRef {
    /// Relative to `bots/<app_id>/` next to the catalog, like `README.md` or `icon.webp`.
    pub path: BotFile,
    /// `SHA3-256` of the file.
    pub sha3: Sha3Hex,
    /// Its size, bytes.
    pub size: u64,
}

/// `history` of a bot. The file is always `history/<app_id>.json` next to the catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HistoryRef {
    /// `SHA3-256` of that file's exact bytes.
    pub sha3: Sha3Hex,
    /// How many releases it holds.
    pub releases: u32,
}

impl HistoryRef {
    /// The history file's path relative to the catalog.
    #[must_use]
    pub fn path(app_id: &AppId) -> String {
        format!("history/{app_id}.json")
    }
}

/// One publisher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CatalogPublisher {
    /// The handle.
    pub handle: Handle,
    /// The publisher file. Its maintainers' logins are last-known names, for display.
    pub publisher: Publisher,
    /// Namespaces whose proof the registry's CI checked when it built this catalog.
    pub verified_namespaces: Vec<VerifiedNamespace>,
}

/// A namespace and what proved it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VerifiedNamespace {
    /// The namespace.
    pub namespace: Namespace,
    /// For `io.github.<login>`: the account that claimed it, whose current login it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github_id: Option<u64>,
    /// For a domain namespace: the proven key its proof file lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<KeyId>,
}
