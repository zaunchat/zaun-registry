//! Matching a verified package with its release row.

use crate::error::{Diagnostic, ErrorCode};
use crate::package::VerifiedPackage;
use crate::spec::{AppId, ReleaseRow};

/// Every way a verified package differs from its release row in `app_id`'s directory: size
/// and SHA3 (`E-DIGEST`), app id (`E-PACKAGE`), version (`E-VERSION`), header hash and
/// signing key (`E-DIGEST`). Empty when they match.
#[must_use]
pub fn package_mismatches(
    app_id: &AppId,
    row: &ReleaseRow,
    pkg: &VerifiedPackage,
) -> Vec<Diagnostic> {
    let v = &row.version;
    let mut out = Vec::new();
    let mut fail = |code, msg: String| out.push(Diagnostic::error(code, format!("{v}: {msg}")));
    if pkg.size != row.size || pkg.sha3 != row.sha3 {
        fail(
            ErrorCode::Digest,
            format!(
                "the file is {} bytes with SHA3 {}; the row says {} bytes, {}",
                pkg.size, pkg.sha3, row.size, row.sha3
            ),
        );
    }
    if pkg.header.app_id != app_id.as_str() {
        fail(
            ErrorCode::Package,
            format!("the package is for {}, not {app_id}", pkg.header.app_id),
        );
    }
    if pkg.header.version != v.as_str() {
        fail(
            ErrorCode::Version,
            format!("the package is version {}", pkg.header.version),
        );
    }
    if pkg.header_hash != row.header_hash {
        fail(
            ErrorCode::Digest,
            format!("the header hash is {}, not the row's", pkg.header_hash),
        );
    }
    if pkg.key != row.key {
        fail(
            ErrorCode::Digest,
            format!(
                "the package is signed by key {}, not the row's {}",
                pkg.key, row.key
            ),
        );
    }
    out
}
