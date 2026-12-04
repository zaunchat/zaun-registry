//! The JSON files `zreg aggregate` writes for the marketplace. Fields are camelCase and keep
//! this order. Objects embedded from a verified catalog (listing, manifest, release, advisory,
//! publisher, preview) keep their own snake_case form. `site/src/lib/types.ts` mirrors this.

use serde::Serialize;
use zaun_registry::spec::{
    Advisory, CatalogPublisher, Category, KeyId, Origin, Profile, RegistryKey, RevokedKey,
};

/// The format version of the generated files.
pub const DATA_SPEC: u32 = 1;

/// `manifest.json`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataManifest {
    /// [`DATA_SPEC`].
    pub spec: u32,
    /// `zreg aggregate <version>`.
    pub generated_by: String,
    /// The time it ran with, Unix seconds.
    pub generated_at: u64,
    /// Each source that verified, in `--source` order.
    pub sources: Vec<SourceSerial>,
    /// Warnings, as `{code, severity, message, hint, file}`.
    pub warnings: Vec<zaun_registry::Diagnostic>,
}

/// A source and the catalog it was built from.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSerial {
    /// The operator's name for it.
    pub source: String,
    /// The registry id.
    pub registry_id: KeyId,
    /// The catalog's serial.
    pub serial: u64,
    /// `SHA3-256` of the catalog bytes.
    pub sha3: String,
}

/// Which registry a bot, publisher or collection came from.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryRef {
    /// The operator's name for the source.
    pub source: String,
    /// The registry's own name (a claim; always shown with the id).
    pub name: String,
    /// The registry id: the key id of the pinned key.
    pub id: KeyId,
    /// Official, community or third party.
    pub origin: Origin,
}

/// One row of `registries.json`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryRow {
    /// Who it is.
    #[serde(flatten)]
    pub registry: RegistryRef,
    /// The operator's `--kind` label.
    pub label: Origin,
    /// The catalog's `registry.profile` (a claim).
    pub profile: Profile,
    /// Where the catalog is published.
    pub catalog_url: String,
    /// The pinned registry public key the catalog verified with (base64url, as in its
    /// `.pub` file). Its key id is `id`.
    pub key: RegistryKey,
    /// The registry's page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    /// Serial, issue time and expiry of the catalog, Unix seconds.
    pub serial: u64,
    /// When it was signed.
    pub issued_at: u64,
    /// When clients stop installing from it.
    pub expires: u64,
    /// Whether it had expired (only with `--allow-expired`).
    pub expired: bool,
    /// How many of its bots the site shows.
    pub bots: usize,
    /// Its `revoked_keys`, as in the catalog.
    pub revoked_keys: Vec<RevokedKey>,
}

/// A publisher as rows show it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublisherRef {
    /// The handle in its registry.
    pub handle: String,
    /// The display name.
    pub name: String,
    /// The site-wide page slug: the handle, or `<handle>-<source>` when another registry
    /// shown first has the same handle.
    pub slug: String,
}

/// One row of `publishers.json`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublisherRow {
    /// Handle, name and slug.
    #[serde(flatten)]
    pub id: PublisherRef,
    /// The registry.
    pub registry: RegistryRef,
    /// The publisher file and its verified namespaces, as in the catalog.
    pub publisher: CatalogPublisher,
    /// The app ids of its shown bots.
    pub bots: Vec<String>,
}

/// One row of `categories.json`.
#[derive(Debug, Serialize)]
pub struct CategoryRow {
    /// The category (`moderation`).
    pub slug: Category,
    /// The app ids in it.
    pub bots: Vec<String>,
}

/// One row of `collections.json`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionRow {
    /// The site-wide slug: the registry's slug, or `<slug>-<source>` on a clash.
    pub slug: String,
    /// The registry.
    pub registry: RegistryRef,
    /// Title and description, as in the catalog.
    pub title: String,
    /// The description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The app ids it lists that the site shows from the same registry, in its order.
    pub bots: Vec<String>,
}

/// One row of `advisories.json`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvisoryRow {
    /// The registry that published it. It applies only to that registry's bots.
    pub registry: RegistryRef,
    /// The advisory, as in the catalog.
    pub advisory: Advisory,
    /// The shown bots of that registry it lists.
    pub bots: Vec<String>,
}
