//! Inspecting a `.zbot` package the way registry CI does: a size cap before parsing, the
//! protocol's own parse and verification with unsigned packages refused, the supported
//! world, the host's manifest rules plus the registry's text rules, and a WebAssembly
//! component validation with the host's feature set.
//!
//! | Step | Code |
//! |---|---|
//! | file over the policy's size | `E-LIMIT` |
//! | malformed container, hash mismatch, manifest ids not the header's | `E-PACKAGE` |
//! | all-zero signature | `E-UNSIGNED` |
//! | signature does not verify | `E-SIGNATURE` |
//! | world not in the protocol's supported list | `E-WORLD` |
//! | manifest fails the host's rules, has unknown members, or bad display text | `E-MANIFEST` |
//! | manifest asks for more memory than the policy allows | `E-LIMIT` |
//! | component is not a valid component-model binary | `E-WASM` |
//!
//! Checks that need a publisher file, earlier releases or a release row (`E-KEY-*`,
//! `E-DIGEST`, `E-VERSION`) are validation's: it compares them with [`VerifiedPackage`].

mod container;
pub(crate) use container::diagnostic as protocol_diagnostic;
mod manifest;
mod wasm;
mod world;

use zaun_community_protocol::keys::PublicKey;
use zaun_community_protocol::signed::BotPackage;

use crate::error::{Diagnostic, ErrorCode};
use crate::spec::limits::PACKAGE_BYTES_MAX;
use crate::spec::{KeyId, Policy, ReleaseManifest, Sha3Hex, Sha256Hex};

pub use wasm::{host_features, validate_component};
pub use world::component_world;

/// The registry policy limits a package must meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackageLimits {
    /// Largest `.zbot` file, bytes. Checked before anything is parsed.
    pub max_bytes: u64,
    /// Largest `limits.memory_bytes` a manifest may ask for; `None` is no cap.
    pub max_memory_bytes: Option<u64>,
}

impl Default for PackageLimits {
    fn default() -> Self {
        Self {
            max_bytes: PACKAGE_BYTES_MAX,
            max_memory_bytes: None,
        }
    }
}

impl From<&Policy> for PackageLimits {
    fn from(policy: &Policy) -> Self {
        Self {
            max_bytes: policy.max_package_bytes.get(),
            max_memory_bytes: policy.max_memory_bytes,
        }
    }
}

/// A package that passed every check of [`inspect`], with what the registry records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedPackage {
    /// The signed header.
    pub header: BotPackage,
    /// The signing key (never absent: unsigned packages are refused).
    pub public_key: PublicKey,
    /// The signing key's id (`PublisherId`), for the release row's `key`.
    pub key: KeyId,
    /// `SHA3-256` of the whole file, for the release row's `sha3`.
    pub sha3: Sha3Hex,
    /// Bytes of the whole file, for the release row's `size`.
    pub size: u64,
    /// `SHA3-256` of the signed header bytes, for the release row's `header_hash`.
    pub header_hash: Sha3Hex,
    /// `SHA3-256` of the manifest bytes, from the header.
    pub manifest_sha3: Sha3Hex,
    /// The verified manifest, with its JSON as read.
    pub manifest: ReleaseManifest,
    /// `SHA-256` of the component bytes: the subject a build attestation names.
    pub component_sha256: Sha256Hex,
}

/// Inspects a `.zbot` file. Unsigned packages are always refused (there is no switch).
///
/// # Errors
/// The first failed check, with the code in the module's table.
pub fn inspect(bytes: &[u8], limits: &PackageLimits) -> Result<VerifiedPackage, Diagnostic> {
    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    if size > limits.max_bytes {
        return Err(Diagnostic::error(
            ErrorCode::Limit,
            format!(
                "the package is {size} bytes; the registry accepts at most {}",
                limits.max_bytes
            ),
        )
        .with_hint("Make the component smaller; the registry policy caps package size."));
    }
    let verified = container::verify(bytes)?;
    let public_key = container::signer(&verified)?;
    wasm::check_world(&verified.header.world)?;
    let manifest = manifest::check(&verified.manifest, limits)?;
    validate_component(&verified.component)?;
    world::check_matches(&verified.header.world, &verified.component)?;
    let component_sha256 = wasm::sha256(&verified.component)?;
    Ok(VerifiedPackage {
        key: KeyId::of(&public_key),
        public_key,
        sha3: Sha3Hex::from_bytes(&zaun_community_protocol::crypto::content_hash(bytes)),
        size,
        header_hash: Sha3Hex::from_bytes(&verified.header_hash),
        manifest_sha3: Sha3Hex::from_bytes(&verified.header.manifest_sha3),
        manifest,
        component_sha256,
        header: verified.header,
    })
}
