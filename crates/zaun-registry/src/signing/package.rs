//! Signing a `.zbot` package with a publisher key, for `zbot sign` and `zbot release`.

use zaun_community_protocol::crypto::content_hash;
use zaun_community_protocol::signed::{
    BotPackage, PackageError, SignedObject as _, parse_package, verify_package, write_package,
};

use crate::error::{Diagnostic, ErrorCode};
use crate::keys::{KeyKind, SecretKeyFile, expect_kind};
use crate::spec::limits::PACKAGE_BYTES_MAX;
use crate::spec::{KeyId, Sha3Hex};

/// A package signed and checked as a host checks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedPackage {
    /// The `.zbot` file.
    pub bytes: Vec<u8>,
    /// `SHA3-256` of the whole file (a release row's `sha3`).
    pub sha3: Sha3Hex,
    /// `SHA3-256` of the header (a release row's `header_hash`).
    pub header_hash: Sha3Hex,
    /// The signing key's id: the publisher id.
    pub key: KeyId,
}

/// The diagnostic for a package the protocol refused, with the same hint everywhere.
#[must_use]
pub fn package_diagnostic(error: &PackageError) -> Diagnostic {
    crate::package::protocol_diagnostic(error)
}

/// Signs a `.zbot` file, unsigned or signed by any key, with `key`. The header is rebuilt
/// with the real publisher key and `created_at` (ms since the epoch, chosen by the caller so
/// builds can be reproducible); its `app_id`, `version` and `world`, the manifest and the
/// component are kept. The result is checked as a host checks it, with unsigned packages
/// refused. Only a key file of kind `publisher` signs a package (SEC-18).
///
/// # Errors
/// `E-KEY-FILE` for a registry key; `E-LIMIT` for a file over the package limit; `E-PACKAGE` when the input is malformed or
/// its parts do not match its header; `E-SIGNATURE` when signing or the check fails.
pub fn sign_package(
    file: &[u8],
    key: &SecretKeyFile,
    created_at: u64,
) -> Result<SignedPackage, Diagnostic> {
    expect_kind(key.kind(), KeyKind::Publisher)?;
    let key = key.secret();
    if u64::try_from(file.len()).unwrap_or(u64::MAX) > PACKAGE_BYTES_MAX {
        return Err(Diagnostic::error(
            ErrorCode::Limit,
            format!("the package is over {PACKAGE_BYTES_MAX} bytes"),
        ));
    }
    let parsed = parse_package(file).map_err(|e| package_diagnostic(&e))?;
    let (manifest_sha3, component_sha3) = (
        content_hash(&parsed.manifest),
        content_hash(&parsed.component),
    );
    if manifest_sha3 != parsed.header.manifest_sha3
        || component_sha3 != parsed.header.component_sha3
    {
        return Err(Diagnostic::error(
            ErrorCode::Package,
            "the package's manifest or component does not match its header",
        )
        .with_hint("Rebuild the package with `zbot pack`; it was changed after packing."));
    }
    let public = key.public_key();
    let id = KeyId::of(&public);
    let header = BotPackage {
        publisher_key: Some(public),
        created_at,
        ..parsed.header
    };
    let signed = header
        .sign(key)
        .map_err(|e| Diagnostic::error(ErrorCode::Signature, format!("signing failed: {e}")))?;
    let bytes = write_package(&signed, &parsed.manifest, &parsed.component).map_err(|e| {
        Diagnostic::error(ErrorCode::Package, format!("cannot write the package: {e}"))
    })?;
    let check = parse_package(&bytes)
        .and_then(|p| verify_package(p, false))
        .map_err(|e| package_diagnostic(&e))?;
    if check.publisher.map(KeyId) != Some(id) {
        return Err(Diagnostic::error(
            ErrorCode::Signature,
            "the signed package does not name the signing key",
        ));
    }
    Ok(SignedPackage {
        sha3: Sha3Hex::from_bytes(&content_hash(&bytes)),
        header_hash: Sha3Hex::from_bytes(&check.header_hash),
        key: id,
        bytes,
    })
}
