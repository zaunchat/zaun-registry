//! `catalog.json`: the signed index a registry publishes. Clients ignore fields they do not
//! know in its own objects and refuse a `spec` they do not support.

mod bot;
pub(crate) mod check;
mod fresh;

pub use bot::{CatalogBot, CatalogPublisher, FileRef, HistoryRef, Latest, VerifiedNamespace};
pub use fresh::{Freshness, Seen};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::advisory::Advisory;
use super::bounded::SpecVersion;
use super::collection::Collection;
use super::key::KeyId;
use super::link::HttpsUrl;
use super::names::{AdvisoryId, Handle, Slug};
use super::registry::{HostList, Profile, RegistryName};
use super::value::Date;

/// The catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Catalog {
    /// Specification version; `1`.
    pub spec: SpecVersion,
    /// Who signed it.
    pub registry: CatalogRegistry,
    /// Strictly greater than every catalog this registry published before. In seconds: it
    /// is never more than a day ahead of a client's clock.
    pub serial: u64,
    /// When it was signed, Unix seconds.
    pub issued_at: u64,
    /// When clients stop installing from it, Unix seconds; at most 45 days after
    /// `issued_at`.
    pub expires: u64,
    /// Every listed bot, ordered by app id.
    pub bots: Vec<CatalogBot>,
    /// Every publisher with a listed bot, ordered by handle.
    pub publishers: Vec<CatalogPublisher>,
    /// Every advisory, ordered by id.
    pub advisories: Vec<Advisory>,
    /// Curated collections, ordered by slug.
    pub collections: Vec<CatalogCollection>,
    /// Proven publisher keys of this registry that no client should trust any more.
    pub revoked_keys: Vec<RevokedKey>,
}

/// `registry` of a catalog. Everything in it is the registry's own claim; a client knows a
/// registry by the key it pinned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CatalogRegistry {
    /// The registry id: the key id of the key that signs this catalog.
    pub id: KeyId,
    /// Display name, always shown with the key fingerprint.
    pub name: RegistryName,
    /// What the registry says it is (never a badge on its own).
    pub profile: Profile,
    /// Where this catalog is published.
    pub catalog_url: HttpsUrl,
    /// A page about the registry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<HttpsUrl>,
    /// Hosts a release `url` in this catalog may name.
    pub artifact_hosts: HostList,
    /// Hosts a package download may be redirected to.
    pub redirect_hosts: HostList,
}

/// One collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CatalogCollection {
    /// The slug.
    pub slug: Slug,
    /// The collection file.
    pub collection: Collection,
}

/// A revoked publisher key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RevokedKey {
    /// The key id.
    pub id: KeyId,
    /// When it was revoked.
    pub revoked: Date,
    /// The publisher whose file owns the key, when its own file revoked it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<Handle>,
    /// The advisory that explains it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advisory: Option<AdvisoryId>,
}
