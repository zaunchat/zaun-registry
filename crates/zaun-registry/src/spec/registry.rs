//! `registry.toml`: a registry's identity and policy.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::bounded::{Bounded, SpecVersion};
use super::host::HostName;
use super::key::{KeyId, RegistryKey};
use super::limits::{
    CATALOG_LIFETIME_DAYS, CATALOG_LIFETIME_DAYS_MAX, PACKAGE_BYTES_MAX, POLICY_HOSTS_MAX,
    REGISTRY_NAME,
};
use super::link::HttpsUrl;
use super::list::{Set, distinct_by_display};
use super::text::Name;

/// A registry's display name.
pub type RegistryName = Name<{ REGISTRY_NAME.0 }, { REGISTRY_NAME.1 }>;
/// A list of host names in a policy.
pub type HostList = Set<HostName, 1, POLICY_HOSTS_MAX>;

distinct_by_display!(HostName);

/// What kind of registry this says it is. Clients never derive a badge from it: only the
/// pinned key that signed a catalog makes it Official or Community.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    /// The Zaun project's own registry; the reserved namespaces are open to it.
    Official,
    /// The Zaun project's reviewed community registry.
    Community,
    /// Anyone else's registry, public or not.
    Private,
}

/// `registry.toml` at the root of a bot repo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RegistryConfig {
    /// Specification version; `1`. It also governs every other input file in the repository.
    pub spec: SpecVersion,
    /// Display name.
    pub name: RegistryName,
    /// What kind of registry it is.
    pub profile: Profile,
    /// The public key that signs `catalog.json`. The registry id is its key id.
    pub key: RegistryKey,
    /// Where `catalog.json` is published. `catalog.json.sig`, `history/` and `bots/` sit
    /// next to it.
    pub catalog_url: HttpsUrl,
    /// A page about the registry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<HttpsUrl>,
    /// Rules the registry's CI applies.
    #[serde(default)]
    pub policy: Policy,
}

impl RegistryConfig {
    /// The registry id: the key id of [`RegistryConfig::key`].
    #[must_use]
    pub fn id(&self) -> KeyId {
        self.key.id()
    }
}

/// `[policy]` of `registry.toml`. Every field has a default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    /// The largest `.zbot` file accepted, bytes (at most 65 MiB).
    pub max_package_bytes: Bounded<1, PACKAGE_BYTES_MAX>,
    /// Hosts an artifact URL may name. On `github.com` the URL must be a release download
    /// of the bot's `source.repo`.
    pub artifact_hosts: HostList,
    /// Hosts a download may be redirected to. A redirect never goes to an artifact host.
    pub redirect_hosts: HostList,
    /// How long a signed catalog is valid, days (1–45).
    pub catalog_lifetime_days: Bounded<1, CATALOG_LIFETIME_DAYS_MAX>,
    /// The largest `limits.memory_bytes` a manifest may ask for, bytes; none means no cap.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_memory_bytes: Option<u64>,
    /// Community profile: the official registry, whose app ids this registry refuses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub official: Option<UpstreamRegistry>,
}

/// `artifact_hosts` by default.
pub const DEFAULT_ARTIFACT_HOSTS: [&str; 1] = ["github.com"];
/// `redirect_hosts` by default: GitHub's release asset hosts.
pub const DEFAULT_REDIRECT_HOSTS: [&str; 2] = [
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

fn hosts(names: &[&str]) -> HostList {
    let parsed = names
        .iter()
        .filter_map(|n| n.parse().ok())
        .collect::<Vec<_>>();
    HostList::try_from(parsed).unwrap_or_default()
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            max_package_bytes: Bounded::clamp(PACKAGE_BYTES_MAX),
            artifact_hosts: hosts(&DEFAULT_ARTIFACT_HOSTS),
            redirect_hosts: hosts(&DEFAULT_REDIRECT_HOSTS),
            catalog_lifetime_days: Bounded::clamp(CATALOG_LIFETIME_DAYS),
            max_memory_bytes: None,
            official: None,
        }
    }
}

/// Another registry, named by its catalog and pinned key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpstreamRegistry {
    /// Its `catalog.json`.
    pub catalog_url: HttpsUrl,
    /// Its catalog signing key.
    pub key: RegistryKey,
}
