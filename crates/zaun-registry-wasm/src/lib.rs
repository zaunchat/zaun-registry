//! A browser verifier for Zaun bot packages and registry catalogs, built with wasm-bindgen.
//!
//! Every export takes bytes and strings and returns a JSON string, and never throws: a
//! failure is reported in the JSON's `errors`, each `{code, message, hint}` with the
//! registry's error codes. The checks are the registry's own (`zaun-registry`) and the
//! protocol's (`zaun-community-protocol`), so a page shows what registry CI and hosts decide.
//!
//! - `inspectPackage(bytes)`: what a `.zbot` file says, and whether it passes. What an
//!   unsigned or badly signed file claims is under `claimed`, never at the top level.
//! - `inspectPackageWith(bytes, maxBytes, maxMemoryBytes)`: the same under a registry's
//!   limits.
//! - `verifyCatalog(bytes, sig, pinnedKeyB64)`: checks `catalog.json` and its signature with
//!   the browser's clock and no stored serial.
//! - `verifyCatalogWith(bytes, sig, pinnedKeyB64, nowSecs, seenJson)`: the same with a given
//!   clock and the `{serial, sha3}` the caller stored for this registry, so it can refuse a
//!   rollback. The caller stores the returned `seen` when `ok`.
//! - `verifyHistory(catalogBytes, sig, pinnedKeyB64, nowSecs, appId, historyBytes)`: checks
//!   `history/<appId>.json` against the hash in the verified catalog.

mod history;
mod inspect;
mod report;
mod verify;

use wasm_bindgen::prelude::wasm_bindgen;

pub use history::{HistoryReport, history};
pub use inspect::{Identity, Inspection, inspect, inspect_with};
pub use report::ErrorReport;
pub use verify::{CatalogReport, SeenInput, verify};

/// `inspectPackage(bytes)`: an [`Inspection`] as JSON.
#[wasm_bindgen(js_name = inspectPackage)]
#[must_use]
pub fn inspect_package(bytes: &[u8]) -> String {
    report::to_json(&inspect(bytes))
}

/// `inspectPackageWith(bytes, maxBytes, maxMemoryBytes)`: an [`Inspection`] as JSON under a
/// registry's limits (`policy.max_package_bytes` and `policy.max_memory_bytes`), so `valid`
/// is the verdict that registry's CI gives. A limit that is not a whole number is refused.
#[wasm_bindgen(js_name = inspectPackageWith)]
#[must_use]
pub fn inspect_package_with(bytes: &[u8], max_bytes: f64, max_memory_bytes: Option<f64>) -> String {
    let memory = max_memory_bytes.map(whole_secs);
    match (whole_secs(max_bytes), memory) {
        (Some(max_bytes), None | Some(Some(_))) => {
            let limits = zaun_registry::package::PackageLimits {
                max_bytes,
                max_memory_bytes: memory.flatten(),
            };
            report::to_json(&inspect_with(bytes, &limits))
        }
        _ => report::to_json(&inspect::bad_limits()),
    }
}

/// `verifyCatalog(bytes, sig, pinnedKeyB64)`: a [`CatalogReport`] as JSON, using the
/// browser's clock and no stored serial (so it cannot detect a rollback by itself).
#[wasm_bindgen(js_name = verifyCatalog)]
#[must_use]
pub fn verify_catalog(bytes: &[u8], sig: &str, pinned_key_b64: &str) -> String {
    let report = match now_secs() {
        Some(now) => verify(bytes, sig, pinned_key_b64, now, None),
        None => CatalogReport::failed(report::no_clock()),
    };
    report::to_json(&report)
}

/// `verifyCatalogWith(bytes, sig, pinnedKeyB64, nowSecs, seenJson)`: a [`CatalogReport`] as
/// JSON. `nowSecs` is Unix time in seconds; `seenJson` is `{"serial": n, "sha3": "<hex>"}` as
/// stored after an earlier success for this registry, or absent.
#[wasm_bindgen(js_name = verifyCatalogWith)]
#[must_use]
pub fn verify_catalog_with(
    bytes: &[u8],
    sig: &str,
    pinned_key_b64: &str,
    now_secs: f64,
    seen_json: Option<String>,
) -> String {
    let report = match (whole_secs(now_secs), SeenInput::parse(seen_json.as_deref())) {
        (Some(now), Ok(seen)) => verify(bytes, sig, pinned_key_b64, now, seen.as_ref()),
        (None, _) => CatalogReport::failed(report::no_clock()),
        (_, Err(e)) => CatalogReport::failed(e),
    };
    report::to_json(&report)
}

/// `verifyHistory(catalogBytes, sig, pinnedKeyB64, nowSecs, appId, historyBytes)`: a
/// [`HistoryReport`] as JSON. A history file is trusted only through this check.
#[wasm_bindgen(js_name = verifyHistory)]
#[must_use]
pub fn verify_history(
    catalog: &[u8],
    sig: &str,
    pinned_key_b64: &str,
    now_secs: f64,
    app_id: &str,
    bytes: &[u8],
) -> String {
    let report = match whole_secs(now_secs) {
        Some(now) => history(catalog, sig, pinned_key_b64, now, app_id, bytes),
        None => HistoryReport {
            ok: false,
            versions: Vec::new(),
            errors: vec![report::no_clock().into()],
        },
    };
    report::to_json(&report)
}

/// A whole number from a JavaScript number (seconds, bytes), refusing what is not one.
fn whole_secs(secs: f64) -> Option<u64> {
    let secs = secs.floor();
    // 2^53: every larger number is beyond any clock and loses precision in JavaScript.
    (secs.is_finite() && (0.0..9_007_199_254_740_992.0).contains(&secs)).then(|| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = secs as u64;
        whole
    })
}

/// The browser's clock, in Unix seconds.
#[cfg(target_arch = "wasm32")]
fn now_secs() -> Option<u64> {
    whole_secs(js_sys::Date::now() / 1000.0)
}

/// Outside a browser there is no clock here; callers use [`verify_catalog_with`].
#[cfg(not(target_arch = "wasm32"))]
const fn now_secs() -> Option<u64> {
    None
}
