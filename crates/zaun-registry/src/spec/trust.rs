//! Build provenance and the separate trust signals a client shows (`spec/trust-signals.md`).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::key::KeyId;
use super::link::HttpsUrl;
use super::names::Login;
use super::text::Text;
use super::value::Sha256Hex;

/// Build provenance of a release: a build attestation the registry's CI verified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Provenance {
    /// The repository whose workflow made the attestation; equal to the listing's
    /// `source.repo`.
    pub repo: HttpsUrl,
    /// The workflow that built the component, `<path>@<ref>`.
    pub workflow: Text<1, 256>,
    /// `SHA-256` of the component bytes, the attestation's subject.
    pub subject_sha256: Sha256Hex,
}

/// Where a client got a bot from, decided only by which pinned key signed the catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// A catalog signed by the official registry key pinned in the client.
    Official,
    /// A catalog signed by the community registry key pinned in the client.
    Community,
    /// A catalog signed by another key the user or operator added.
    ThirdParty,
    /// No verified catalog: a file or a bare URL.
    Direct,
}

/// The trust signals of one release as a client derived them. Each is shown on its own;
/// none is merged into a single "verified" mark.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TrustSignals {
    /// Where it came from: gives the Official, Community or "From ⟨registry⟩" mark.
    pub origin: Origin,
    /// The registry id that signed the catalog; none for [`Origin::Direct`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registry: Option<KeyId>,
    /// The file's `SHA3-256` equals the one in the verified catalog.
    pub integrity: bool,
    /// The package signature verifies with the release's key, which registry CI matched to a
    /// key of the publisher.
    pub publisher_signature: bool,
    /// The publisher's maintainers' last-known GitHub logins (CI checked each against its
    /// numeric account id).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub github_linked: Vec<Login>,
    /// The app id sits under a namespace the publisher proved.
    pub namespace_verified: bool,
    /// The registry verified a build attestation from the declared source repository.
    pub build_provenance: bool,
    /// A source repository and a pinned commit are listed.
    pub source_available: bool,
}

impl TrustSignals {
    /// Accepted into the community registry after maintainer review (not an audit).
    #[must_use]
    pub fn community_reviewed(&self) -> bool {
        self.origin == Origin::Community
    }

    /// Signed by the pinned official registry key.
    #[must_use]
    pub fn official(&self) -> bool {
        self.origin == Origin::Official
    }
}
