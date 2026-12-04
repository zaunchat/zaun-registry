//! Keys and key ids, in the protocol's own encodings (base64url without padding).

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};
use zaun_community_protocol::crypto::publisher_id;
use zaun_community_protocol::ids::PublisherId;
use zaun_community_protocol::keys::{PUBLIC_KEY_LEN, PublicKey};

use super::checked::string_schema;

/// Characters of base64url without padding for `n` bytes.
const fn b64_len(n: usize) -> usize {
    (n * 4).div_ceil(3)
}

/// A key id: `SHA3-256("zaun/publisher-id/v1" ‖ 0x00 ‖ public key)`, the protocol's
/// `PublisherId`, as 43 base64url characters. It names publisher keys and registry keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct KeyId(pub PublisherId);

impl KeyId {
    /// The id of `key`.
    #[must_use]
    pub fn of(key: &PublicKey) -> Self {
        Self(publisher_id(key))
    }
}

impl From<PublisherId> for KeyId {
    fn from(id: PublisherId) -> Self {
        Self(id)
    }
}

impl std::str::FromStr for KeyId {
    type Err = String;

    /// Parses the 43-character base64url form, exactly as [`std::fmt::Display`] writes it.
    fn from_str(text: &str) -> Result<Self, String> {
        PublisherId::from_b64(text)
            .map(Self)
            .map_err(|e| format!("invalid key id: {e}"))
    }
}

impl std::fmt::Display for KeyId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.to_b64())
    }
}

impl JsonSchema for KeyId {
    fn schema_name() -> Cow<'static, str> {
        "KeyId".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let len = b64_len(32);
        let value = string_schema(
            "Key id (PublisherId), base64url without padding.",
            Some("^[A-Za-z0-9_-]{43}$"),
            len,
            len,
        );
        Schema::try_from(value).unwrap_or_default()
    }
}

/// A composite public key (ML-DSA-65 + Ed25519, 1985 bytes) as base64url without padding.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RegistryKey(pub PublicKey);

impl RegistryKey {
    /// The key's id.
    #[must_use]
    pub fn id(&self) -> KeyId {
        KeyId::of(&self.0)
    }
}

impl JsonSchema for RegistryKey {
    fn schema_name() -> Cow<'static, str> {
        "RegistryKey".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let len = b64_len(PUBLIC_KEY_LEN);
        let value = string_schema(
            "Composite public key, base64url without padding.",
            Some("^[A-Za-z0-9_-]+$"),
            len,
            len,
        );
        Schema::try_from(value).unwrap_or_default()
    }
}
