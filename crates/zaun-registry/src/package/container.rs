//! The container and its signature, through the protocol's own `parse_package` and
//! `verify_package` (never restated here).

use zaun_community_protocol::keys::PublicKey;
use zaun_community_protocol::signed::{
    PackageError, VerifiedPackage, parse_package, verify_package,
};

use crate::error::{Diagnostic, ErrorCode};

/// Registry CI never accepts unsigned packages (SEC-1).
const ALLOW_UNSIGNED: bool = false;

/// Parses and verifies `bytes`, refusing unsigned packages.
pub(super) fn verify(bytes: &[u8]) -> Result<VerifiedPackage, Diagnostic> {
    let parsed = parse_package(bytes).map_err(|e| diagnostic(&e))?;
    verify_package(parsed, ALLOW_UNSIGNED).map_err(|e| diagnostic(&e))
}

/// The signing key of a verified package. A package that verified with unsigned refused
/// always has one; this keeps that true even if the protocol changes.
pub(super) fn signer(verified: &VerifiedPackage) -> Result<PublicKey, Diagnostic> {
    match (&verified.publisher, &verified.header.publisher_key) {
        (Some(_), Some(key)) => Ok(key.clone()),
        _ => Err(diagnostic(&PackageError::Unsigned)),
    }
}

/// The diagnostic for a protocol package error.
pub(crate) fn diagnostic(e: &PackageError) -> Diagnostic {
    let (code, hint) = match e {
        PackageError::Unsigned => (ErrorCode::Unsigned, None),
        PackageError::Signature(_) => (ErrorCode::Signature, None),
        PackageError::Malformed(_) => (
            ErrorCode::Package,
            Some(
                "The file is not a .zbot package, or it is cut short or has extra bytes; rebuild it with `zbot release`.",
            ),
        ),
        PackageError::ManifestHash | PackageError::ComponentHash => (
            ErrorCode::Package,
            Some("The file was changed after it was signed; rebuild and sign it again."),
        ),
        PackageError::Manifest => (
            ErrorCode::Package,
            Some(
                "The manifest's app_id and version must equal the package header's; rebuild with `zbot release`.",
            ),
        ),
    };
    let d = Diagnostic::error(code, format!("package: {e}"));
    match hint {
        Some(h) => d.with_hint(h),
        None => d,
    }
}
