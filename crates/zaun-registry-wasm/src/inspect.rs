//! `inspectPackage`: what a `.zbot` file says about itself, whether its signature verifies,
//! and whether it passes the registry's package checks.

use serde::Serialize;
use serde_json::Value;
use zaun_community_protocol::crypto::{content_hash, publisher_id};
use zaun_community_protocol::signed::{parse_package, verify_package};
use zaun_registry::package::{PackageLimits, inspect as registry_inspect};
use zaun_registry::signing::package_diagnostic;
use zaun_registry::spec::limits::PACKAGE_BYTES_MAX;
use zaun_registry::spec::to_hex;
use zaun_registry::{Diagnostic, ErrorCode};

use crate::report::ErrorReport;

/// What a package's header says about itself. Shown as fact only once the signature
/// verifies; otherwise it is only what the file claims.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Identity {
    /// The header's app id.
    pub app_id: Option<String>,
    /// The header's version.
    pub version: Option<String>,
    /// The header's WIT world.
    pub world: Option<String>,
    /// The id of the key the header names, base64url.
    pub publisher_id: Option<String>,
    /// The header's `created_at`, ms since the epoch.
    pub created_at: Option<u64>,
    /// The manifest JSON as packed, when it is JSON.
    pub manifest: Option<Value>,
}

/// The result of `inspectPackage`. Fields the file does not yield are `null`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Inspection {
    /// The verified identity (app id, version, world, signer, manifest), present only when
    /// `signed_ok`; its fields are flattened into the top level.
    #[serde(flatten)]
    pub identity: Identity,
    /// What an unsigned or badly signed file claims about itself, never to be shown as
    /// fact; `null` when the signature verifies.
    pub claimed: Option<Identity>,
    /// Whether the publisher signature verifies (unsigned packages never do).
    pub signed_ok: bool,
    /// Whether every registry package check passed under the limits given (the defaults,
    /// or the registry policy's for `inspectPackageWith`): signature, hashes, world,
    /// manifest and WebAssembly component.
    pub valid: bool,
    /// `SHA3-256` of the whole file, hex.
    pub sha3: Option<String>,
    /// `SHA3-256` of the header bytes, hex.
    pub header_hash: Option<String>,
    /// The header's `SHA3-256` of the manifest, hex.
    pub manifest_sha3: Option<String>,
    /// Bytes of the WebAssembly component.
    pub component_size: Option<u64>,
    /// Bytes of the whole file.
    pub size: u64,
    /// What failed, first failure first.
    pub errors: Vec<ErrorReport>,
}

impl Inspection {
    fn push(&mut self, d: Diagnostic) {
        if !self.errors.iter().any(|e| e.code == d.code.as_str()) {
            self.errors.push(d.into());
        }
    }
}

/// Inspects a `.zbot` file under the default limits. Never panics.
#[must_use]
pub fn inspect(bytes: &[u8]) -> Inspection {
    inspect_with(bytes, &PackageLimits::default())
}

/// Inspects a `.zbot` file under `limits` (a registry's policy). Never panics; every
/// failure is in `errors`.
#[must_use]
pub fn inspect_with(bytes: &[u8], limits: &PackageLimits) -> Inspection {
    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    let mut out = Inspection {
        identity: Identity::default(),
        claimed: None,
        signed_ok: false,
        valid: false,
        sha3: None,
        header_hash: None,
        manifest_sha3: None,
        component_size: None,
        size,
        errors: Vec::new(),
    };
    let cap = limits.max_bytes.min(PACKAGE_BYTES_MAX);
    if size > cap {
        let message = format!("the file is {size} bytes; packages are at most {cap}");
        out.push(Diagnostic::error(ErrorCode::Limit, message));
        return out;
    }
    out.sha3 = Some(to_hex(&content_hash(bytes)));
    let parsed = match parse_package(bytes) {
        Ok(p) => p,
        Err(e) => {
            out.push(package_diagnostic(&e));
            return out;
        }
    };
    let h = &parsed.header;
    let identity = Identity {
        app_id: Some(h.app_id.clone()),
        version: Some(h.version.clone()),
        world: Some(h.world.clone()),
        publisher_id: h.publisher_key.as_ref().map(|k| publisher_id(k).to_b64()),
        created_at: Some(h.created_at),
        manifest: serde_json::from_slice(&parsed.manifest).ok(),
    };
    out.header_hash = Some(to_hex(&content_hash(&parsed.header_bytes)));
    out.manifest_sha3 = Some(to_hex(&h.manifest_sha3));
    out.component_size = u64::try_from(parsed.component.len()).ok();
    match verify_package(parsed, false) {
        Ok(_) => {
            out.signed_ok = true;
            out.identity = identity;
        }
        Err(e) => {
            out.claimed = Some(identity);
            out.push(package_diagnostic(&e));
        }
    }
    if let Err(d) = registry_inspect(bytes, limits) {
        out.push(d);
    }
    out.valid = out.signed_ok && out.errors.is_empty();
    out
}

/// The report for limits that are not whole numbers.
pub(crate) fn bad_limits() -> Inspection {
    let mut out = inspect_with(&[], &PackageLimits::default());
    out.errors.clear();
    out.push(
        Diagnostic::error(
            ErrorCode::Limit,
            "the limits given are not whole numbers of bytes",
        )
        .with_hint("Pass the registry policy's max_package_bytes and max_memory_bytes."),
    );
    out
}
