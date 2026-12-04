//! `catalog.json.sig`: signing a catalog's exact bytes, and decoding the signature file.

use zaun_community_protocol::b64;
use zaun_community_protocol::crypto;
use zaun_community_protocol::keys::{SIGNATURE_LEN, Signature};

use crate::error::{Diagnostic, ErrorCode};
use crate::keys::{KeyKind, SecretKeyFile, expect_kind};
use crate::spec::CATALOG_CONTEXT;
use crate::spec::limits::CATALOG_BYTES_MAX;

/// The longest signature file read, bytes: the signature plus trailing white space.
pub const SIGNATURE_TEXT_BYTES_MAX: usize = 8192;

pub(super) fn signature_error(message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(ErrorCode::CatalogSignature, message).in_file("catalog.json.sig")
}

pub(super) fn too_large(len: usize) -> Diagnostic {
    Diagnostic::error(
        ErrorCode::Limit,
        format!("the catalog is {len} bytes, over the {CATALOG_BYTES_MAX}-byte limit"),
    )
    .in_file("catalog.json")
}

/// Signs the exact bytes of `catalog.json` with the registry key. Returns the content of
/// `catalog.json.sig`: base64url without padding, with no newline (a writer may add one).
/// Only a key file of kind `registry` signs a catalog (SEC-18).
///
/// # Errors
/// `E-KEY-FILE` for a publisher key, `E-LIMIT` for a catalog no client would read,
/// `E-CATALOG-SIGNATURE` when signing fails.
pub fn sign_catalog(registry_key: &SecretKeyFile, catalog: &[u8]) -> Result<String, Diagnostic> {
    expect_kind(registry_key.kind(), KeyKind::Registry)?;
    if catalog.len() > CATALOG_BYTES_MAX {
        return Err(too_large(catalog.len()));
    }
    let sig = crypto::sign(registry_key.secret(), CATALOG_CONTEXT, catalog)
        .map_err(|e| signature_error(format!("signing failed: {e}")))?;
    Ok(b64::encode(sig.as_bytes()))
}

/// Decodes the content of `catalog.json.sig`. Trailing space, tab, CR and LF are ignored;
/// anything else that is not the encoding of one signature is refused.
///
/// # Errors
/// `E-CATALOG-SIGNATURE`.
pub fn decode_signature(text: &str) -> Result<Signature, Diagnostic> {
    if text.len() > SIGNATURE_TEXT_BYTES_MAX {
        return Err(signature_error("the signature file is too large"));
    }
    let text = text.trim_end_matches([' ', '\t', '\r', '\n']);
    let bad = || signature_error("the signature file is not one base64url signature");
    if text.len() != b64::encoded_len(SIGNATURE_LEN) {
        return Err(bad());
    }
    let bytes = b64::decode(text).map_err(|_| bad())?;
    Signature::from_bytes(&bytes).map_err(|_| bad())
}
