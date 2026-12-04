//! What a release asks for beyond, or no longer asks for compared with, an earlier release.
//! The delta is for people to read. A host or app decides whether an update needs the
//! owner's approval by comparing the installed grants with the new manifest's request
//! (the protocol's `Grants::within`), never from this delta.

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};
use zaun_community_protocol::bits::Permissions;

use super::ids::Version;

/// A yes/no capability of a manifest.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityFlag {
    /// `message_content`.
    MessageContent,
    /// `members`.
    Members,
    /// `presence`.
    Presence,
    /// `timers`.
    Timers,
    /// `attachments`.
    Attachments,
    /// `voice`.
    Voice,
    /// `dms`.
    Dms,
}

/// A value that changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Change<T> {
    /// Before.
    pub from: T,
    /// After.
    pub to: T,
}

/// The difference between the manifest of `from` and this release's manifest. Empty lists
/// and unchanged values are left out. For display only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PermissionDelta {
    /// The release compared with. In a catalog: the highest version below this one that is
    /// not yanked. A client that knows the installed version shows the delta from it.
    pub from: Version,
    /// Permission bits asked for now and not before (a decimal string, like manifests).
    #[serde(default, skip_serializing_if = "Permissions::is_empty")]
    #[schemars(schema_with = "permissions_schema")]
    pub permissions_added: Permissions,
    /// Permission bits no longer asked for.
    #[serde(default, skip_serializing_if = "Permissions::is_empty")]
    #[schemars(schema_with = "permissions_schema")]
    pub permissions_removed: Permissions,
    /// Capabilities asked for now and not before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities_added: Vec<CapabilityFlag>,
    /// Capabilities no longer asked for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities_removed: Vec<CapabilityFlag>,
    /// Internet hosts asked for now and not before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub network_added: Vec<String>,
    /// Internet hosts no longer asked for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub network_removed: Vec<String>,
    /// Local network addresses asked for now and not before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub local_network_added: Vec<String>,
    /// Local network addresses no longer asked for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub local_network_removed: Vec<String>,
    /// Event types asked for now and not before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events_added: Vec<String>,
    /// Event types no longer asked for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events_removed: Vec<String>,
    /// The storage quota, bytes, when it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage_bytes: Option<Change<u64>>,
    /// The manifest's `update_url`, when it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_url: Option<Change<Option<String>>>,
    /// Settings added, with whether each is secret.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub config_added: Vec<ConfigKeyAdded>,
    /// Settings removed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub config_removed: Vec<String>,
    /// `limits.memory_bytes`, when it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_bytes: Option<Change<Option<u64>>>,
    /// `limits.cpu_ms`, when it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_ms: Option<Change<Option<u32>>>,
}

/// A setting a release adds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ConfigKeyAdded {
    /// The setting's key.
    pub key: String,
    /// Whether the setting holds a secret, like a token.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
}

impl PermissionDelta {
    /// Whether the release asks for more grants than `from` (permission bits, capabilities,
    /// hosts or storage). A display hint only: a host decides with `Grants::within` against
    /// what is installed. Event types are not grants.
    #[must_use]
    pub fn widens(&self) -> bool {
        !self.permissions_added.is_empty()
            || !self.capabilities_added.is_empty()
            || !self.network_added.is_empty()
            || !self.local_network_added.is_empty()
            || self.storage_bytes.is_some_and(|c| c.to > c.from)
    }
}

/// The schema of protocol permission bits: a decimal string of a `u64`.
pub(crate) fn permissions_schema(_: &mut SchemaGenerator) -> Schema {
    schemars::json_schema!({
        "type": "string",
        "pattern": "^(0|[1-9][0-9]{0,19})$",
        "description": "Permission bits, a decimal string."
    })
}
