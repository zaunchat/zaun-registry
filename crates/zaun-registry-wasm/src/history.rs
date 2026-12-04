//! `verifyHistory`: a history file, checked against a catalog verified first.

use serde::Serialize;
use zaun_registry::keys::public_key_from_b64;
use zaun_registry::signing::{verify_catalog, verify_history};
use zaun_registry::spec::RegistryKey;

use crate::report::ErrorReport;

/// The result of `verifyHistory`. When `ok` is false, only `errors` is meaningful.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HistoryReport {
    /// The history file matches the verified catalog's hash and format.
    pub ok: bool,
    /// Its releases' versions, highest first.
    pub versions: Vec<String>,
    /// Why it was refused.
    pub errors: Vec<ErrorReport>,
}

/// Verifies the catalog as `verifyCatalogWith` does (no stored serial), then the history
/// file of `app_id` against it.
#[must_use]
pub fn history(
    catalog: &[u8],
    sig: &str,
    pinned_key_b64: &str,
    now: u64,
    app_id: &str,
    bytes: &[u8],
) -> HistoryReport {
    let checked = public_key_from_b64(pinned_key_b64)
        .and_then(|k| verify_catalog(&RegistryKey(k), catalog, sig, now, None))
        .and_then(|v| verify_history(&v, app_id, bytes));
    match checked {
        Ok(h) => HistoryReport {
            ok: true,
            versions: h.releases.iter().map(|r| r.version.to_string()).collect(),
            errors: Vec::new(),
        },
        Err(d) => HistoryReport {
            ok: false,
            versions: Vec::new(),
            errors: vec![d.into()],
        },
    }
}
